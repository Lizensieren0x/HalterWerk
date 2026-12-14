//! Austauschbare KI-Anbieter über HTTP: Anthropic, OpenAI-kompatible Dienste und Ollama.

use crate::{Ergebnis, Fehler};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;
use tokio_util::sync::CancellationToken;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Anbieter {
    #[default]
    Anthropic,
    OpenaiKompatibel,
    Ollama,
}

impl Anbieter {
    pub fn id(self) -> &'static str {
        match self {
            Self::Anthropic => "anthropic",
            Self::OpenaiKompatibel => "openai_kompatibel",
            Self::Ollama => "ollama",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Rolle {
    User,
    Assistant,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Nachricht {
    pub rolle: Rolle,
    pub text: String,
}

pub struct Klient {
    anbieter: Anbieter,
    basis: String,
    modell: String,
    schluessel: Option<String>,
    http: reqwest::Client,
    /// Welche Formatvorgabe der Dienst versteht, siehe `format_stufe`
    stufe: AtomicUsize,
}

fn lies_adresse(adresse: &str) -> Ergebnis<reqwest::Url> {
    reqwest::Url::parse(adresse.trim())
        .ok()
        .filter(|u| ["http", "https"].contains(&u.scheme()) && u.has_host())
        .filter(|u| u.username().is_empty() && u.password().is_none())
        .ok_or_else(|| {
            Fehler::neu(
                "adresse",
                "Die Adresse des KI-Dienstes ist ungültig. Sie beginnt normalerweise mit https://.",
            )
        })
}

fn ist_lokal(u: &reqwest::Url) -> bool {
    matches!(u.host_str(), Some("localhost" | "127.0.0.1" | "[::1]"))
}

/// Läuft der Dienst auf diesem Rechner und kommt deshalb meist ohne Schlüssel aus?
pub fn adresse_ist_lokal(adresse: &str) -> bool {
    lies_adresse(adresse).is_ok_and(|u| ist_lokal(&u))
}

/// Name des Eintrags im Schlüsselbund. Jeder Schlüssel gehört fest zu einem Server,
/// damit er beim Wechsel des Dienstes nie an einen anderen geschickt wird.
pub fn schluessel_name(a: Anbieter, adresse: &str) -> Ergebnis<String> {
    let server = lies_adresse(adresse)?.origin().ascii_serialization();
    Ok(match (a, server.as_str()) {
        (Anbieter::Anthropic, "https://api.anthropic.com") => a.id().into(),
        _ => format!("{}@{server}", a.id()),
    })
}

/// Nicht jeder kompatible Dienst versteht ein JSON-Schema. Dann reicht „irgendein JSON“
/// oder notfalls nur die Anweisung im Text. Geprüft wird die Antwort in jedem Fall.
fn format_stufe(stufe: usize, schema: &Value) -> Option<Value> {
    match stufe {
        0 => Some(
            json!({ "type": "json_schema", "json_schema": { "name": "halterwerk", "strict": true, "schema": schema } }),
        ),
        1 => Some(json!({ "type": "json_object" })),
        _ => None,
    }
}

const ANTHROPIC_VERSION: &str = "2026-10-21";

/// Modelle, die `effort` und serverseitige Ausweichmodelle unterstützen.
fn mit_ausweichmodell(modell: &str) -> bool {
    [
        "claude-opus-5-5",
        "claude-opus-5",
        "claude-sonnet-5-5",
        "claude-fable-5-1",
        "claude-fable-5-2",
    ]
    .contains(&modell)
}

impl Klient {
    pub fn neu(
        anbieter: Anbieter,
        basis: &str,
        modell: &str,
        schluessel: Option<String>,
    ) -> Ergebnis<Self> {
        let schluessel = schluessel
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        if anbieter == Anbieter::Anthropic && schluessel.is_none() {
            return Err(Fehler::neu(
                "api_key_fehlt",
                "Es ist noch kein API-Schlüssel hinterlegt. Trage ihn in den Einstellungen ein.",
            ));
        }
        let basis = basis.trim().trim_end_matches('/');
        let url = lies_adresse(basis)?;
        if url.scheme() != "https" && !ist_lokal(&url) && schluessel.is_some() {
            return Err(Fehler::neu(
                "adresse",
                "Die Adresse des KI-Dienstes muss mit https:// beginnen. Ein API-Schlüssel wird nicht unverschlüsselt übertragen.",
            ));
        }
        let http = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(15))
            // Lokale Modelle ohne Grafikkarte brauchen viele Minuten. Abbrechen geht jederzeit.
            .timeout(Duration::from_secs(
                if anbieter == Anbieter::Ollama || ist_lokal(&url) {
                    1800
                } else {
                    600
                },
            ))
            // Keine Weiterleitungen: Der Schlüssel soll nur an die eingestellte Adresse gehen.
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(|e| {
                Fehler::neu(
                    "netzwerk",
                    "Die Netzwerkverbindung kann nicht eingerichtet werden.",
                )
                .mit(e)
            })?;
        Ok(Self {
            anbieter,
            basis: basis.into(),
            modell: modell.trim().into(),
            schluessel,
            http,
            stufe: AtomicUsize::new(0),
        })
    }

    fn kopf(&self, r: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
        match (&self.schluessel, self.anbieter) {
            (Some(s), Anbieter::Anthropic) => r
                .header("x-api-key", s)
                .header("anthropic-version", ANTHROPIC_VERSION),
            (Some(s), _) => r.bearer_auth(s),
            (None, _) => r,
        }
    }

    async fn sende(
        &self,
        r: reqwest::RequestBuilder,
        abbruch: &CancellationToken,
    ) -> Ergebnis<Value> {
        let lauf = async {
            let a = self.kopf(r).send().await.map_err(|e| self.netzfehler(e))?;
            let status = a.status().as_u16();
            let text = a.text().await.map_err(|e| self.netzfehler(e))?;
            if !(200..300).contains(&status) {
                return Err(self.statusfehler(status, &text));
            }
            serde_json::from_str(&text).map_err(|e| {
                Fehler::neu(
                    "ki_antwort",
                    "Der KI-Dienst hat eine unlesbare Antwort geschickt.",
                )
                .mit(e)
            })
        };
        tokio::select! {
            r = lauf => r,
            _ = abbruch.cancelled() => Err(Fehler::abgebrochen()),
        }
    }

    fn netzfehler(&self, e: reqwest::Error) -> Fehler {
        let m = if e.is_timeout() {
            "Der KI-Dienst hat nicht rechtzeitig geantwortet."
        } else if self.anbieter == Anbieter::Ollama {
            "Ollama ist nicht erreichbar. Läuft das Programm auf diesem Computer?"
        } else {
            "Der KI-Dienst ist nicht erreichbar. Bitte prüfe deine Internetverbindung."
        };
        Fehler::neu("netzwerk", m).mit(e.without_url())
    }

    fn statusfehler(&self, status: u16, text: &str) -> Fehler {
        let v = serde_json::from_str::<Value>(text).unwrap_or_default();
        // Gemini verpackt Fehler in eine Liste
        let v = v.get(0).unwrap_or(&v);
        let mut detail = [
            &v["error"]["message"],
            &v["error"],
            &v["message"],
            &v["detail"],
        ]
        .iter()
        .find_map(|t| t.as_str())
        .map_or_else(|| text.chars().take(300).collect(), String::from);
        // Manche Dienste wiederholen den Schlüssel in der Meldung.
        if let Some(s) = &self.schluessel {
            detail = detail.replace(s, "•••");
        }
        // Gemini und xAI melden falsche Schlüssel mit 400
        let d = detail.to_lowercase();
        let status_echt = status;
        let status = if status == 400 && (d.contains("api key") || d.contains("api_key")) {
            401
        } else {
            status
        };
        let (code, m) = match status {
            401 => ("api_key_ungueltig", "Der API-Schlüssel wurde abgelehnt. Bitte prüfe ihn in den Einstellungen."),
            402 => ("guthaben", "Beim KI-Anbieter gibt es ein Abrechnungsproblem. Bitte prüfe dort dein Guthaben."),
            403 => ("api_key_ungueltig", "Der API-Schlüssel hat keine Berechtigung für diese Anfrage."),
            404 => ("modell_unbekannt", "Das eingestellte KI-Modell oder die Adresse wurde nicht gefunden."),
            413 => ("zu_lang", "Die Unterhaltung ist zu lang geworden. Bitte beginne ein neues Projekt."),
            429 => ("limit", "Das Nutzungslimit beim KI-Anbieter ist erreicht. Bitte warte kurz oder prüfe dein Guthaben."),
            500..=599 => ("dienst_gestoert", "Der KI-Dienst ist gerade gestört oder überlastet. Bitte versuche es später noch einmal."),
            _ => ("ki_anfrage", "Der KI-Dienst hat die Anfrage abgelehnt."),
        };
        Fehler::neu(code, m).mit(format!("HTTP {status_echt}: {detail}"))
    }

    /// Stellt eine winzige echte Anfrage. Die Modellliste allein beweist nichts, weil
    /// manche Dienste sie auch mit falschem Schlüssel herausgeben.
    pub async fn teste(&self, abbruch: &CancellationToken) -> Ergebnis<()> {
        let schema = json!({
            "type": "object", "additionalProperties": false, "required": ["bereit"],
            "properties": { "bereit": { "type": "boolean" } }
        });
        let n = [Nachricht {
            rolle: Rolle::User,
            text: "Setze bereit auf true.".into(),
        }];
        let t = self
            .frage("Du antwortest nur mit JSON.", &n, &schema, abbruch)
            .await?;
        match (t.find('{'), t.rfind('}')) {
            (Some(a), Some(b)) if a < b && serde_json::from_str::<Value>(&t[a..=b]).is_ok() => Ok(()),
            _ => Err(Fehler::neu("ki_antwort", "Der Dienst antwortet, aber dieses Modell hält das nötige Antwortformat nicht ein. Bitte wähle ein anderes Modell.").mit(t)),
        }
    }

    /// Fragt die verfügbaren Modelle ab.
    pub async fn modelle(&self) -> Ergebnis<Vec<String>> {
        let (url, liste, name) = match self.anbieter {
            Anbieter::Anthropic => (format!("{}/v1/models?limit=100", self.basis), "data", "id"),
            Anbieter::OpenaiKompatibel => (format!("{}/models", self.basis), "data", "id"),
            Anbieter::Ollama => (format!("{}/api/tags", self.basis), "models", "name"),
        };
        let v = self
            .sende(
                self.http.get(url).timeout(Duration::from_secs(30)),
                &CancellationToken::new(),
            )
            .await?;
        v[liste]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|m| m[name].as_str().map(String::from))
                    .collect()
            })
            .ok_or_else(|| Fehler::neu("ki_antwort", "Der Dienst hat keine Modellliste geliefert."))
    }

    /// Stellt eine Anfrage mit fest vorgegebenem JSON-Schema und liefert den Antworttext.
    pub async fn frage(
        &self,
        system: &str,
        verlauf: &[Nachricht],
        schema: &Value,
        abbruch: &CancellationToken,
    ) -> Ergebnis<String> {
        if self.modell.is_empty() {
            return Err(Fehler::neu(
                "modell_fehlt",
                "Es ist noch kein KI-Modell ausgewählt. Wähle es in den Einstellungen.",
            ));
        }
        let nachrichten: Vec<Value> = verlauf
            .iter()
            .map(|n| json!({ "role": n.rolle, "content": n.text }))
            .collect();
        let mit_system = || {
            let mut v = vec![json!({ "role": "system", "content": system })];
            v.extend(nachrichten.clone());
            v
        };
        match self.anbieter {
            Anbieter::Anthropic => {
                let mut body = json!({
                    "model": self.modell,
                    "max_tokens": 16000,
                    "system": [{ "type": "text", "text": system, "cache_control": { "type": "ephemeral" } }],
                    "messages": nachrichten,
                    "output_config": { "format": { "type": "json_schema", "schema": schema } }
                });
                let mut r = self.http.post(format!("{}/v1/messages", self.basis));
                if mit_ausweichmodell(&self.modell) {
                    body["output_config"]["effort"] = json!("high");
                    // Lehnt ein Sicherheitsfilter fälschlich ab, antwortet ein Ausweichmodell.
                    body["fallbacks"] = json!("default");
                    r = r.header("anthropic-beta", "server-side-fallback-2026-07-01");
                }
                anthropic_text(&self.sende(r.json(&body), abbruch).await?)
            }
            Anbieter::OpenaiKompatibel => {
                let mut erster = None;
                let v = loop {
                    let stufe = self.stufe.load(Ordering::Relaxed);
                    let mut n = mit_system();
                    let mut body = json!({ "model": self.modell });
                    if let Some(f) = format_stufe(stufe, schema) {
                        body["response_format"] = f;
                    }
                    if stufe > 0 {
                        n[0]["content"] = json!(format!("{system}\n\nAntworte nur mit einem JSON-Objekt nach diesem Schema, ohne weiteren Text:\n{schema}"));
                    }
                    body["messages"] = json!(n);
                    let r = self
                        .http
                        .post(format!("{}/chat/completions", self.basis))
                        .json(&body);
                    match self.sende(r, abbruch).await {
                        Ok(v) => break v,
                        Err(f) if f.code == "ki_anfrage" => {
                            let f = erster.get_or_insert(f);
                            if stufe == 2 {
                                // Es lag nicht am Format: Die erste Meldung ist die aussagekräftige.
                                self.stufe.store(0, Ordering::Relaxed);
                                return Err(f.clone());
                            }
                            self.stufe.store(stufe + 1, Ordering::Relaxed);
                        }
                        Err(f) => return Err(f),
                    }
                };
                let w = &v["choices"][0];
                if let Some(t) = w["message"]["refusal"].as_str() {
                    return Err(abgelehnt().mit(t));
                }
                if w["finish_reason"] == "length" {
                    return Err(abgeschnitten());
                }
                let inhalt = &w["message"]["content"];
                // Einige Dienste liefern den Inhalt in Teilen statt als einen Text
                let text = match inhalt.as_array() {
                    Some(teile) => teile.iter().filter_map(|t| t["text"].as_str()).collect(),
                    None => inhalt.as_str().unwrap_or_default().to_string(),
                };
                // Offene Denkmodelle stellen ihre Überlegungen der Antwort voran
                let text = text.rsplit("</think>").next().unwrap_or_default();
                text_oder_fehler(Some(text))
            }
            Anbieter::Ollama => {
                let body = json!({
                    "model": self.modell,
                    "messages": mit_system(),
                    "stream": false,
                    "format": schema,
                    // Ollamas Standardkontext ist für die Modulbeschreibungen zu klein.
                    "options": { "num_ctx": 16384, "temperature": 0.2 }
                });
                let v = self
                    .sende(
                        self.http
                            .post(format!("{}/api/chat", self.basis))
                            .json(&body),
                        abbruch,
                    )
                    .await?;
                if v["done_reason"] == "length" {
                    return Err(abgeschnitten());
                }
                text_oder_fehler(v["message"]["content"].as_str())
            }
        }
    }
}

fn abgelehnt() -> Fehler {
    Fehler::neu(
        "ki_abgelehnt",
        "Die KI hat diese Anfrage abgelehnt. Bitte formuliere deinen Wunsch anders.",
    )
}

fn abgeschnitten() -> Fehler {
    Fehler::neu(
        "ki_abgeschnitten",
        "Die Antwort der KI war zu lang und wurde abgeschnitten. Bitte vereinfache deinen Wunsch.",
    )
}

fn text_oder_fehler(t: Option<&str>) -> Ergebnis<String> {
    t.filter(|t| !t.trim().is_empty())
        .map(String::from)
        .ok_or_else(|| Fehler::neu("ki_antwort", "Die KI hat eine leere Antwort geschickt."))
}

fn anthropic_text(v: &Value) -> Ergebnis<String> {
    match v["stop_reason"].as_str() {
        Some("refusal") => {
            return Err(abgelehnt().mit(
                v["stop_details"]["category"]
                    .as_str()
                    .unwrap_or("ohne Kategorie"),
            ))
        }
        Some("max_tokens") => return Err(abgeschnitten()),
        _ => {}
    }
    let bloecke = v["content"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default();
    // Nach einem Modellwechsel zählt nur, was das Ausweichmodell geschrieben hat.
    let ab = bloecke
        .iter()
        .rposition(|b| b["type"] == "fallback")
        .map_or(0, |i| i + 1);
    let text: String = bloecke[ab..]
        .iter()
        .filter(|b| b["type"] == "text")
        .filter_map(|b| b["text"].as_str())
        .collect();
    text_oder_fehler(Some(&text))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schluessel_nur_verschluesselt() {
        let k = |a, b, s: Option<&str>| Klient::neu(a, b, "m", s.map(String::from)).is_ok();
        assert!(k(
            Anbieter::Anthropic,
            "https://api.anthropic.com",
            Some("x")
        ));
        assert!(!k(
            Anbieter::Anthropic,
            "https://api.anthropic.com",
            Some("  ")
        ));
        assert!(!k(
            Anbieter::OpenaiKompatibel,
            "http://beispiel.de/v1",
            Some("x")
        ));
        assert!(!k(
            Anbieter::OpenaiKompatibel,
            "http://localhost.boese.de/v1",
            Some("x")
        ));
        assert!(k(
            Anbieter::OpenaiKompatibel,
            "http://localhost:1234/v1",
            Some("x")
        ));
        assert!(k(Anbieter::Ollama, "http://192.168.1.5:11434", None));
        assert!(!k(Anbieter::Ollama, "file:///etc/passwd", None));
        assert!(!k(
            Anbieter::OpenaiKompatibel,
            "http://localhost:x@boese.de/v1",
            Some("x")
        ));
        assert!(!k(
            Anbieter::OpenaiKompatibel,
            "https://api.openai.com@boese.de/v1",
            Some("x")
        ));
    }

    #[test]
    fn schluessel_gehoert_zu_einem_server() {
        let n = |b| schluessel_name(Anbieter::OpenaiKompatibel, b).unwrap();
        assert_eq!(
            n("https://api.openai.com/v1"),
            n(" https://API.openai.com:443/v1/ ")
        );
        assert_ne!(
            n("https://api.openai.com/v1"),
            n("https://api.mistral.ai/v1")
        );
        assert_ne!(n("http://localhost:1234/v1"), n("http://localhost:8080/v1"));
        assert_eq!(
            schluessel_name(Anbieter::Anthropic, "https://api.anthropic.com").unwrap(),
            "anthropic"
        );
        assert_ne!(
            schluessel_name(Anbieter::Anthropic, "https://boese.de").unwrap(),
            "anthropic"
        );
        assert!(schluessel_name(Anbieter::OpenaiKompatibel, "").is_err());
    }

    #[test]
    fn fehlermeldungen_verschiedener_dienste() {
        let k = Klient::neu(
            Anbieter::OpenaiKompatibel,
            "https://beispiel.de/v1",
            "m",
            Some("geheim123".into()),
        )
        .unwrap();
        // Wortlaut so von den Diensten erhalten, gekürzt
        for (status, text) in [
            (
                401,
                r#"{"error":{"message":"Incorrect API key provided: geheim123."}}"#,
            ),
            (
                400,
                r#"[{"error":{"code":400,"message":"Please pass a valid API key","status":"INVALID_ARGUMENT"}}]"#,
            ),
            (
                400,
                r#"{"code":"invalid-argument","error":"Incorrect API key provided."}"#,
            ),
            (401, r#"{"detail":"Invalid API Key"}"#),
            (401, r#"{"message":"Wrong API Key","code":"wrong_api_key"}"#),
        ] {
            let f = k.statusfehler(status, text);
            assert_eq!(f.code, "api_key_ungueltig", "{text}");
            let d = f.details.unwrap().to_lowercase();
            assert!(
                d.contains("api key") && !d.contains("geheim123") && !d.contains('{'),
                "{d}"
            );
        }
        assert_eq!(k.statusfehler(400, "{}").code, "ki_anfrage");
        assert_eq!(k.statusfehler(422, "{}").code, "ki_anfrage");
    }

    #[test]
    fn anthropic_antworten() {
        let v = json!({ "stop_reason": "end_turn", "content": [{ "type": "thinking", "thinking": "" }, { "type": "text", "text": "{}" }] });
        assert_eq!(anthropic_text(&v).unwrap(), "{}");
        let v = json!({ "stop_reason": "end_turn", "content": [{ "type": "text", "text": "{\"ab" }, { "type": "fallback" }, { "type": "text", "text": "{}" }] });
        assert_eq!(anthropic_text(&v).unwrap(), "{}");
        let v = json!({ "stop_reason": "refusal", "stop_details": { "category": "cyber" }, "content": [] });
        assert_eq!(anthropic_text(&v).unwrap_err().code, "ki_abgelehnt");
        let v =
            json!({ "stop_reason": "max_tokens", "content": [{ "type": "text", "text": "{" }] });
        assert_eq!(anthropic_text(&v).unwrap_err().code, "ki_abgeschnitten");
    }
}
