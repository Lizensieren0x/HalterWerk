// Gerätehalterung: U-Halterung mit Rückwand als Anschlag, Kabelöffnung und Lüftungsschlitzen.
// SPDX-License-Identifier: LicenseRef-Halterwerk-Privat
// Druck: Rückwand liegt auf dem Druckbett, ohne Stützstrukturen.
include <halterwerk/_gemeinsam.scad>

/* [Gerät] */
// Breite des Geräts in mm
geraet_breite = 100; // [10:0.5:300]
// Höhe des Geräts in mm
geraet_hoehe = 30; // [5:0.5:200]
// Zusätzliches Spiel je Seite in mm
spiel = 0.5; // [0:0.1:5]

/* [Halterung] */
// Wie weit das Gerät umschlossen wird, in mm
tiefe = 60; // [15:1:245]
// Wandstärke in mm
wandstaerke = 3; // [2:0.1:12]
// Breite der Befestigungslaschen in mm
laschen_breite = 18; // [10:0.5:60]
// Dicke der Befestigungslaschen in mm
laschen_dicke = 5; // [2:0.1:15]
// Verstärkung in der Ecke zwischen Wand und Lasche in mm
verstaerkung = 3; // [0:0.5:20]

/* [Kabel und Lüftung] */
// Breite der Kabelöffnung in der Rückwand in mm (0 = keine)
kabel_breite = 30; // [0:1:280]
// Höhe der Kabelöffnung ab der Tischplatte in mm
kabel_hoehe = 15; // [0:1:200]
// Anzahl der Lüftungsschlitze im Boden
lueftungsschlitze = 5; // [0:1:30]

/* [Schrauben] */
// Schraubendurchmesser in mm
schraube_d = 4; // [2.5:0.5:8]
// Schrauben je Lasche
schrauben_je_seite = 2; // [1:1:6]
// Senkung für Senkkopfschrauben
senkung = true;

module geraetehalterung(geraet_breite = 100, geraet_hoehe = 30, spiel = 0.5, tiefe = 60, wandstaerke = 3,
                        laschen_breite = 18, laschen_dicke = 5, verstaerkung = 3,
                        kabel_breite = 30, kabel_hoehe = 15, lueftungsschlitze = 5,
                        schraube_d = 4, schrauben_je_seite = 2, senkung = true) {
    ib = geraet_breite + 2 * spiel;
    ih = geraet_hoehe + spiel;
    gesamt = tiefe + wandstaerke;
    schlitz_b = 4;
    schlitz_l = tiefe - 16;
    hw_pruefe_senkung(schraube_d, laschen_dicke, senkung);
    hw_pruefe_lasche(laschen_breite - verstaerkung, schraube_d);
    hw_pruefe_lochabstand(gesamt, schrauben_je_seite, schraube_d);
    assert(laschen_dicke + verstaerkung <= ih, "Laschendicke plus Verstärkung ist größer als die Höhe der Halterung.");
    assert(kabel_breite <= ib - 4, "Die Kabelöffnung ist breiter als die Rückwand.");
    assert(kabel_hoehe <= ih - 2, "Die Kabelöffnung ist höher als die Rückwand.");
    assert(lueftungsschlitze == 0 || ib / lueftungsschlitze >= schlitz_b + 3, "Zu viele Lüftungsschlitze für diese Gerätebreite.");
    assert(lueftungsschlitze == 0 || schlitz_l >= 6, "Für Lüftungsschlitze muss die Tiefe mindestens 22 mm betragen.");
    echo(HW_ERWARTET = [ib + 2 * wandstaerke + 2 * laschen_breite, ih + wandstaerke, gesamt]);
    echo(HW_DURCHBRUECHE = 2 * schrauben_je_seite + lueftungsschlitze);
    difference() {
        union() {
            linear_extrude(gesamt) hw_hutprofil(ib, ih, wandstaerke, laschen_breite, laschen_dicke, verstaerkung, spiel);
            // Rückwand
            cuboid([ib + 2, ih + 1, wandstaerke], anchor = BACK + BOTTOM);
        }
        hw_laschenbohrungen(ib, wandstaerke, laschen_breite, laschen_dicke, gesamt, schraube_d, schrauben_je_seite, senkung, verstaerkung);
        // Kabelöffnung, zur Tischplatte hin offen: Stecker müssen nicht durchgefädelt werden
        if (kabel_breite > 0 && kabel_hoehe > 0)
            translate([0, 1, -1]) cuboid([kabel_breite, kabel_hoehe + 1, wandstaerke + 2], anchor = BACK + BOTTOM);
        if (lueftungsschlitze > 0) for (x = hw_positionen(ib, lueftungsschlitze))
            translate([x - ib / 2, -ih + 0.5, wandstaerke + 8])
                cuboid([schlitz_b, wandstaerke + 2, schlitz_l], anchor = BACK + BOTTOM);
    }
}

geraetehalterung(geraet_breite, geraet_hoehe, spiel, tiefe, wandstaerke, laschen_breite, laschen_dicke, verstaerkung,
                 kabel_breite, kabel_hoehe, lueftungsschlitze, schraube_d, schrauben_je_seite, senkung);