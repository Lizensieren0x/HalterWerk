// Offener Kabelkanal mit Haltelippen, Kabelauslässen und Schraublöchern im Boden.
// SPDX-License-Identifier: LicenseRef-Halterwerk-Privat
// Druck: Boden auf dem Druckbett, ohne Stützstrukturen (Lippen mit 45 Grad).
include <halterwerk/_gemeinsam.scad>

/* [Kanal] */
// Länge des Kanals in mm
laenge = 150; // [20:1:400]
// Innere Breite in mm
innen_breite = 30; // [12:0.5:150]
// Innere Höhe in mm
innen_hoehe = 25; // [5:0.5:120]
// Wandstärke in mm
wandstaerke = 2.4; // [1.2:0.1:8]
// Bodendicke in mm
boden_dicke = 4; // [1.2:0.1:10]
// Haltelippen gegen herausfallende Kabel in mm (0 = keine)
lippe = 4; // [0:0.5:30]

/* [Kabelauslässe] */
// Auslässe je Seitenwand
auslaesse = 2; // [0:1:20]
// Breite eines Auslasses in mm
auslass_breite = 8; // [3:0.5:50]

/* [Schrauben] */
// Schraubendurchmesser in mm
schraube_d = 4; // [2.5:0.5:8]
// Anzahl der Schrauben im Boden
schrauben = 2; // [0:1:12]
// Senkung für Senkkopfschrauben
senkung = true;

module kabelkanal(laenge = 150, innen_breite = 30, innen_hoehe = 25, wandstaerke = 2.4, boden_dicke = 4, lippe = 4,
                  auslaesse = 2, auslass_breite = 8, schraube_d = 4, schrauben = 2, senkung = true) {
    b = innen_breite + 2 * wandstaerke;
    h = innen_hoehe + boden_dicke;
    if (schrauben > 0) {
        hw_pruefe_senkung(schraube_d, boden_dicke, senkung);
        hw_pruefe_lasche(innen_breite, schraube_d);
        hw_pruefe_lochabstand(laenge, schrauben, schraube_d);
    }
    assert(2 * lippe <= innen_breite - 3, "Die Haltelippen lassen weniger als 3 mm Öffnung zum Einlegen der Kabel.");
    assert(lippe + 1 < innen_hoehe, "Die Haltelippen sind zu groß für die Kanalhöhe.");
    assert(auslaesse == 0 || laenge / auslaesse >= auslass_breite + 6, "Zu viele oder zu breite Kabelauslässe für diese Länge.");
    echo(HW_ERWARTET = [laenge, b, h]);
    echo(HW_DURCHBRUECHE = schrauben);
    difference() {
        // Querschnitt in YZ, entlang X extrudiert
        xrot(90) yrot(90) linear_extrude(laenge) difference() {
            rect([b, h], chamfer = [0, 0, 0.8, 0.8], anchor = FRONT);
            back(boden_dicke) polygon(lippe > 0
                ? [[-innen_breite / 2, 0], [innen_breite / 2, 0], [innen_breite / 2, innen_hoehe - lippe - 1],
                   [innen_breite / 2 - lippe, innen_hoehe - 1], [innen_breite / 2 - lippe, innen_hoehe + 1],
                   [-innen_breite / 2 + lippe, innen_hoehe + 1], [-innen_breite / 2 + lippe, innen_hoehe - 1],
                   [-innen_breite / 2, innen_hoehe - lippe - 1]]
                : [[-innen_breite / 2, 0], [innen_breite / 2, 0], [innen_breite / 2, innen_hoehe + 1], [-innen_breite / 2, innen_hoehe + 1]]);
        }
        // Auslässe: nach oben offen, damit Kabel eingelegt statt gefädelt werden
        if (auslaesse > 0) for (x = hw_positionen(laenge, auslaesse))
            translate([x, 0, boden_dicke + 3]) cuboid([auslass_breite, b + 2, h], anchor = BOTTOM);
        if (schrauben > 0) for (x = hw_positionen(laenge, schrauben))
            translate([x, 0, boden_dicke]) xrot(180) hw_schraubloch(schraube_d, boden_dicke, senkung);
    }
}

kabelkanal(laenge, innen_breite, innen_hoehe, wandstaerke, boden_dicke, lippe, auslaesse, auslass_breite,
           schraube_d, schrauben, senkung);