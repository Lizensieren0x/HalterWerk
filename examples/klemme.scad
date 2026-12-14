// Klemme - erstellt mit Halterwerk. Alle Maße in mm.
// BOSL2 muss hier stehen: Neue OpenSCAD-Versionen geben $-Variablen nicht durch „use“ weiter.
include <BOSL2/std.scad>
use <halterwerk/klemme.scad>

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

klemme(
    durchmesser = durchmesser,
    spiel = spiel,
    breite = breite,
    wandstaerke = wandstaerke,
    laschen_breite = laschen_breite,
    laschen_dicke = laschen_dicke,
    schraube_d = schraube_d,
    schrauben_je_seite = schrauben_je_seite,
    senkung = senkung
);
