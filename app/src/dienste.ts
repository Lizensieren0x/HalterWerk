import type { Anbieter } from "./api";

export interface Dienst {
  id: string;
  name: string;
  anbieter: Anbieter;
  adresse: string;
  modell: string;
  /** Wo es den API-Schlüssel gibt */
  schluesselVon?: string;
  hinweis?: string;
}

const kompatibel = (id: string, name: string, adresse: string, schluesselVon: string): Dienst => ({ id, name, anbieter: "openai_kompatibel", adresse, modell: "", schluesselVon });

// Jede Adresse wurde am 14.12.2026 mit ungültigem Schlüssel angesprochen und hat wie erwartet abgelehnt.
// Modellnamen stehen hier bewusst nicht, weil sie schnell veralten. Sie kommen live vom Dienst.
export const DIENSTE: Dienst[] = [
  {
    id: "claude",
    name: "Claude (Anthropic)",
    anbieter: "anthropic",
    adresse: "https://api.anthropic.com",
    modell: "claude-opus-5-5",
    schluesselVon: "platform.claude.com",
    hinweis: "Lehnt ein Sicherheitsfilter eine Anfrage ab, antwortet automatisch ein Ausweichmodell von Claude.",
  },
  kompatibel("openai", "OpenAI (ChatGPT)", "https://api.openai.com/v1", "platform.openai.com"),
  kompatibel("gemini", "Google Gemini", "https://generativelanguage.googleapis.com/v1beta/openai", "aistudio.google.com"),
  kompatibel("mistral", "Mistral", "https://api.mistral.ai/v1", "console.mistral.ai"),
  kompatibel("openrouter", "OpenRouter (viele Anbieter)", "https://openrouter.ai/api/v1", "openrouter.ai"),
  kompatibel("deepseek", "DeepSeek", "https://api.deepseek.com/v1", "platform.deepseek.com"),
  kompatibel("xai", "xAI (Grok)", "https://api.x.ai/v1", "console.x.ai"),
  kompatibel("cohere", "Cohere", "https://api.cohere.ai/compatibility/v1", "dashboard.cohere.com"),
  kompatibel("together", "Together AI", "https://api.together.xyz/v1", "api.together.ai"),
  kompatibel("cerebras", "Cerebras", "https://api.cerebras.ai/v1", "cloud.cerebras.ai"),
  kompatibel("huggingface", "Hugging Face", "https://router.huggingface.co/v1", "huggingface.co"),
  kompatibel("ollama-cloud", "Ollama Cloud", "https://ollama.com/v1", "ollama.com"),
  {
    id: "ollama",
    name: "Ollama (auf deinem Computer)",
    anbieter: "ollama",
    adresse: "http://localhost:11434",
    modell: "",
    hinweis: "Kostenlos und ohne Internet. Ollama muss installiert sein. Ohne passende Grafikkarte dauert eine Antwort mehrere Minuten, und kleine Modelle machen deutlich mehr Fehler.",
  },
];

export const EIGENER: Dienst = {
  id: "eigener",
  name: "Anderer Dienst",
  anbieter: "openai_kompatibel",
  adresse: "",
  modell: "",
  hinweis: "Für jeden Dienst und jedes lokale Programm mit OpenAI-kompatibler Schnittstelle. Die Adresse steht in der Anleitung des Dienstes, oft als „Base URL“.",
};

/** Findet den Dienst zu gespeicherten Einstellungen. Eine abweichende Adresse gilt als eigener Dienst. */
export function dienstZu(anbieter: Anbieter, adresse: string): Dienst {
  const a = adresse.trim().replace(/\/+$/, "");
  const genau = DIENSTE.find((d) => d.anbieter === anbieter && d.adresse === a);
  return genau ?? (anbieter === "openai_kompatibel" ? EIGENER : DIENSTE.find((d) => d.anbieter === anbieter)!);
}