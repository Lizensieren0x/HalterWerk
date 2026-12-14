// U-Halterung - erstellt mit Halterwerk. Alle Maße in mm.
// BOSL2 muss hier stehen: Neue OpenSCAD-Versionen geben $-Variablen nicht durch „use“ weiter.
include <BOSL2/std.scad>
use <halterwerk/u_halterung.scad>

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

u_halterung(
    innen_breite = innen_breite,
    innen_hoehe = innen_hoehe,
    spiel = spiel,
    tiefe = tiefe,
    wandstaerke = wandstaerke,
    laschen_breite = laschen_breite,
    laschen_dicke = laschen_dicke,
    verstaerkung = verstaerkung,
    schraube_d = schraube_d,
    schrauben_je_seite = schrauben_je_seite,
    senkung = senkung
);
