import { useEffect, useRef, useState } from "react";
import * as THREE from "three";
import { OrbitControls } from "three/examples/jsm/controls/OrbitControls.js";
import { STLLoader } from "three/examples/jsm/loaders/STLLoader.js";
import { alsFehler, api, type Fehler } from "./api";
import { Fehlerbox } from "./bausteine";

interface Szene {
  zeige: (daten: ArrayBuffer) => void;
  einpassen: () => void;
  ende: () => void;
}

function baueSzene(ziel: HTMLElement): Szene {
  const renderer = new THREE.WebGLRenderer({ antialias: true, alpha: true });
  renderer.setPixelRatio(Math.min(window.devicePixelRatio, 2));
  ziel.appendChild(renderer.domElement);

  const szene = new THREE.Scene();
  const kamera = new THREE.PerspectiveCamera(40, 1, 0.5, 8000);
  kamera.up.set(0, 0, 1);
  szene.add(new THREE.HemisphereLight(0xffffff, 0x8899a0, 2.2));
  const licht = new THREE.DirectionalLight(0xffffff, 2.2);
  licht.position.set(0.6, -1, 1.4);
  szene.add(licht);

  const steuerung = new OrbitControls(kamera, renderer.domElement);
  const gruppe = new THREE.Group();
  szene.add(gruppe);
  let groesse = new THREE.Vector3(100, 100, 50);
  let erstes = true;

  const male = () => renderer.render(szene, kamera);
  steuerung.addEventListener("change", male);

  const leere = () => {
    for (const o of [...gruppe.children] as (THREE.Mesh | THREE.LineSegments)[]) {
      o.geometry.dispose();
      (o.material as THREE.Material).dispose();
      gruppe.remove(o);
    }
  };

  const einpassen = () => {
    const r = groesse.length() / 2;
    const abstand = (r / Math.sin((kamera.fov * Math.PI) / 360) / Math.min(1, kamera.aspect)) * 1.1;
    steuerung.target.set(0, 0, groesse.z / 2);
    kamera.position.copy(new THREE.Vector3(0.75, -1, 0.8).normalize().multiplyScalar(abstand).add(steuerung.target));
    steuerung.update();
    male();
  };

  const beobachter = new ResizeObserver(() => {
    const { clientWidth: b, clientHeight: h } = ziel;
    if (!b || !h) return;
    renderer.setSize(b, h);
    kamera.aspect = b / h;
    kamera.updateProjectionMatrix();
    male();
  });
  beobachter.observe(ziel);

  return {
    einpassen,
    zeige(daten) {
      const geometrie = new STLLoader().parse(daten);
      geometrie.computeBoundingBox();
      const kasten = geometrie.boundingBox!;
      const mitte = kasten.getCenter(new THREE.Vector3());
      // Mittig auf das gedachte Druckbett stellen
      geometrie.translate(-mitte.x, -mitte.y, -kasten.min.z);
      const neu = kasten.getSize(new THREE.Vector3());
      leere();
      gruppe.add(new THREE.Mesh(geometrie, new THREE.MeshStandardMaterial({ color: 0xf2a93b, roughness: 0.6 })));
      gruppe.add(new THREE.LineSegments(new THREE.EdgesGeometry(geometrie, 25), new THREE.LineBasicMaterial({ color: 0x5a3a08 })));
      const feld = Math.ceil((Math.max(neu.x, neu.y) * 1.6) / 20) * 20;
      const gitter = new THREE.GridHelper(feld, feld / 10, 0x7f9aa3, 0xb9c8cd);
      gitter.rotation.x = Math.PI / 2;
      gitter.position.z = -0.05;
      gruppe.add(gitter);
      // Blickwinkel beibehalten, solange sich die Größe kaum ändert
      const neuEinpassen = erstes || Math.abs(neu.length() / groesse.length() - 1) > 0.25;
      groesse = neu;
      erstes = false;
      if (neuEinpassen) einpassen();
      else male();
    },
    ende() {
      beobachter.disconnect();
      steuerung.dispose();
      leere();
      renderer.dispose();
      renderer.domElement.remove();
    },
  };
}

/** Zeigt genau das Mesh, das OpenSCAD erzeugt hat und das exportiert wird. */
export function Vorschau({ nummer, veraltet }: { nummer: number | null; veraltet: boolean }) {
  const ziel = useRef<HTMLDivElement>(null);
  const szene = useRef<Szene | null>(null);
  const [fehler, setFehler] = useState<Fehler | null>(null);
  const [gezeigt, setGezeigt] = useState<number | null>(null);

  useEffect(() => {
    try {
      szene.current = baueSzene(ziel.current!);
    } catch (e) {
      setFehler({ code: "webgl", meldung: "Die 3D-Vorschau kann auf diesem Computer nicht angezeigt werden. Prüfung und Export funktionieren trotzdem.", details: String(e) });
    }
    return () => {
      szene.current?.ende();
      szene.current = null;
    };
  }, []);

  useEffect(() => {
    if (nummer === null || !szene.current) return;
    let aktuell = true;
    api
      .stl(nummer)
      .then((d) => {
        if (!aktuell) return;
        szene.current?.zeige(d);
        setFehler(null);
        setGezeigt(nummer);
      })
      .catch((e) => aktuell && alsFehler(e).code !== "modell_veraltet" && setFehler(alsFehler(e)));
    return () => {
      aktuell = false;
    };
  }, [nummer]);

  return (
    <div className="vorschau" data-gezeigt={gezeigt ?? ""}>
      <div ref={ziel} className={`leinwand${veraltet ? " veraltet" : ""}`} role="img" aria-label="3D-Vorschau des Modells" />
      {fehler && <Fehlerbox fehler={fehler} />}
      {gezeigt !== null && !fehler && (
        <button className="einpassen" onClick={() => szene.current?.einpassen()}>
          Ansicht zurücksetzen
        </button>
      )}
    </div>
  );
}
