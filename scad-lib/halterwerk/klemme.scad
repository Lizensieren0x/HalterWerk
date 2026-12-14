// Klemme / Schelle für runde Gegenstände: Kabel, Kabelbündel, Rohre.
// SPDX-License-Identifier: LicenseRef-Halterwerk-Privat
// Druck: liegend wie ausgegeben, ohne Stützstrukturen.
include <halterwerk/_gemeinsam.scad>

/* [Gegenstand] */
// Durchmesser von Kabel, Bündel oder Rohr in mm
durchmesser = 20; // [3:0.5:150]
// Spiel im Durchmesser in mm (negativ = klemmt)
spiel = 0.5; // [-2:0.1:5]

/* [Klemme] */
// Breite der Klemme (Druckhöhe) in mm
breite = 15; // [8:0.5:100]
// Wandstärke in mm
wandstaerke = 3; // [2:0.1:12]
// Breite der Befestigungslaschen in mm
laschen_breite = 15; // [10:0.5:60]
// Dicke der Befestigungslaschen in mm
laschen_dicke = 4; // [2:0.1:15]

/* [Schrauben] */
// Schraubendurchmesser in mm
schraube_d = 4; // [2.5:0.5:8]
// Schrauben je Lasche
schrauben_je_seite = 1; // [1:1:4]
// Senkung für Senkkopfschrauben
senkung = true;

module klemme(durchmesser = 20, spiel = 0.5, breite = 15, wandstaerke = 3, laschen_breite = 15, laschen_dicke = 4,
              schraube_d = 4, schrauben_je_seite = 1, senkung = true) {
    d = durchmesser + spiel;
    assert(d >= 2, "Durchmesser plus Spiel muss mindestens 2 mm betragen.");
    hw_pruefe_senkung(schraube_d, laschen_dicke, senkung);
    hw_pruefe_lasche(laschen_breite, schraube_d);
    hw_pruefe_lochabstand(breite, schrauben_je_seite, schraube_d);
    assert(laschen_dicke <= d / 2 + wandstaerke, "Die Laschen sind dicker als die halbe Klemme. Bitte Laschendicke verringern.");
    echo(HW_ERWARTET = [d + 2 * wandstaerke + 2 * laschen_breite, d + wandstaerke, breite]);
    echo(HW_DURCHBRUECHE = 2 * schrauben_je_seite);
    difference() {
        linear_extrude(breite) difference() {
            union() {
                fwd(d / 2) circle(d = d + 2 * wandstaerke, $fn = 96);
                rect([d + 2 * wandstaerke, d / 2], anchor = BACK);
                rect([d + 2 * wandstaerke + 2 * laschen_breite, laschen_dicke], anchor = BACK);
            }
            fwd(d / 2) circle(d = d, $fn = 96);
            back(1) rect([d, d / 2 + 1], anchor = BACK);
            // Alles oberhalb der Tischfläche abschneiden
            rect([d + 2 * wandstaerke + 1, wandstaerke + d], anchor = FRONT);
        }
        hw_laschenbohrungen(d, wandstaerke, laschen_breite, laschen_dicke, breite, schraube_d, schrauben_je_seite, senkung, 0);
    }
}

klemme(durchmesser, spiel, breite, wandstaerke, laschen_breite, laschen_dicke, schraube_d, schrauben_je_seite, senkung);