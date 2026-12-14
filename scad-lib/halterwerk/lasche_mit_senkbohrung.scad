// Flache Befestigungslasche mit Senkbohrungen oder Langlöchern.
// SPDX-License-Identifier: LicenseRef-Halterwerk-Privat
// Druck: flach auf dem Druckbett, ohne Stützstrukturen.
include <halterwerk/_gemeinsam.scad>
include <BOSL2/rounding.scad>

/* [Form] */
// Länge in mm
laenge = 60; // [12:0.5:250]
// Breite in mm
breite = 20; // [9:0.5:150]
// Dicke in mm
dicke = 5; // [1.6:0.1:20]
// Eckenradius in mm
eckenradius = 4; // [0:0.5:30]
// Fase an der Oberkante in mm
fase = 0.6; // [0:0.1:3]

/* [Schrauben] */
// Schraubendurchmesser in mm
schraube_d = 4; // [2.5:0.5:8]
// Anzahl der Bohrungen
bohrungen = 2; // [1:1:10]
// Länge der Langlöcher in mm (0 = runde Löcher)
langloch = 0; // [0:0.5:60]
// Senkung für Senkkopfschrauben
senkung = true;

module lasche_mit_senkbohrung(laenge = 60, breite = 20, dicke = 5, eckenradius = 4, fase = 0.6,
                              schraube_d = 4, bohrungen = 2, langloch = 0, senkung = true) {
    hw_pruefe_senkung(schraube_d, dicke, senkung);
    hw_pruefe_lasche(breite, schraube_d);
    assert(laenge / bohrungen >= hw_kopf_d(schraube_d) + 4 + langloch,
        str("Die Lasche ist zu kurz für ", bohrungen, " Bohrungen dieser Größe."));
    assert(eckenradius <= min(laenge, breite) / 2, "Der Eckenradius ist größer als die halbe Breite.");
    assert(fase < dicke / 2, "Die Fase ist zu groß für diese Dicke.");
    assert(eckenradius == 0 || fase <= eckenradius, "Die Fase darf nicht größer als der Eckenradius sein.");
    echo(HW_ERWARTET = [laenge, breite, dicke]);
    echo(HW_DURCHBRUECHE = bohrungen);
    difference() {
        offset_sweep(rect([laenge, breite], rounding = eckenradius, $fn = 48), height = dicke,
            top = fase > 0 ? os_chamfer(width = fase) : [], anchor = BOTTOM);
        for (x = hw_positionen(laenge, bohrungen))
            translate([x - laenge / 2, 0, dicke]) xrot(180) hw_schraubloch(schraube_d, dicke, senkung, langloch);
    }
}

lasche_mit_senkbohrung(laenge, breite, dicke, eckenradius, fase, schraube_d, bohrungen, langloch, senkung);