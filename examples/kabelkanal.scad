// Kabelkanal - erstellt mit Halterwerk. Alle Maße in mm.
// BOSL2 muss hier stehen: Neue OpenSCAD-Versionen geben $-Variablen nicht durch „use“ weiter.
include <BOSL2/std.scad>
use <halterwerk/kabelkanal.scad>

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

kabelkanal(
    laenge = laenge,
    innen_breite = innen_breite,
    innen_hoehe = innen_hoehe,
    wandstaerke = wandstaerke,
    boden_dicke = boden_dicke,
    lippe = lippe,
    auslaesse = auslaesse,
    auslass_breite = auslass_breite,
    schraube_d = schraube_d,
    schrauben = schrauben,
    senkung = senkung
);
