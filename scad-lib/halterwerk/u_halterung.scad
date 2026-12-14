// U-Halterung (Hutprofil) zum Anschrauben unter eine Platte.
// SPDX-License-Identifier: LicenseRef-Halterwerk-Privat
// Druck: liegend wie ausgegeben, ohne Stützstrukturen.
include <halterwerk/_gemeinsam.scad>

/* [Gegenstand] */
// Breite des Gegenstands in mm
innen_breite = 60; // [5:0.5:300]
// Höhe des Gegenstands in mm
innen_hoehe = 40; // [3:0.5:200]
// Zusätzliches Spiel je Seite in mm
spiel = 0.5; // [0:0.1:5]

/* [Halterung] */
// Tiefe der Halterung (Druckhöhe) in mm
tiefe = 30; // [10:1:250]
// Wandstärke in mm
wandstaerke = 4; // [2:0.1:12]
// Breite der Befestigungslaschen in mm
laschen_breite = 20; // [10:0.5:60]
// Dicke der Befestigungslaschen in mm
laschen_dicke = 5; // [2:0.1:15]
// Verstärkung in der Ecke zwischen Wand und Lasche in mm
verstaerkung = 4; // [0:0.5:20]

/* [Schrauben] */
// Schraubendurchmesser in mm
schraube_d = 4; // [2.5:0.5:8]
// Schrauben je Lasche
schrauben_je_seite = 1; // [1:1:6]
// Senkung für Senkkopfschrauben
senkung = true;

module u_halterung(innen_breite = 60, innen_hoehe = 40, spiel = 0.5, tiefe = 30, wandstaerke = 4,
                   laschen_breite = 20, laschen_dicke = 5, verstaerkung = 4,
                   schraube_d = 4, schrauben_je_seite = 1, senkung = true) {
    ib = innen_breite + 2 * spiel;
    ih = innen_hoehe + spiel;
    hw_pruefe_senkung(schraube_d, laschen_dicke, senkung);
    hw_pruefe_lasche(laschen_breite - verstaerkung, schraube_d);
    hw_pruefe_lochabstand(tiefe, schrauben_je_seite, schraube_d);
    assert(laschen_dicke + verstaerkung <= ih, "Laschendicke plus Verstärkung ist größer als die Höhe der Halterung.");
    echo(HW_ERWARTET = [ib + 2 * wandstaerke + 2 * laschen_breite, ih + wandstaerke, tiefe]);
    echo(HW_DURCHBRUECHE = 2 * schrauben_je_seite);
    difference() {
        linear_extrude(tiefe) hw_hutprofil(ib, ih, wandstaerke, laschen_breite, laschen_dicke, verstaerkung, spiel);
        hw_laschenbohrungen(ib, wandstaerke, laschen_breite, laschen_dicke, tiefe, schraube_d, schrauben_je_seite, senkung, verstaerkung);
    }
}

u_halterung(innen_breite, innen_hoehe, spiel, tiefe, wandstaerke, laschen_breite, laschen_dicke,
            verstaerkung, schraube_d, schrauben_je_seite, senkung);