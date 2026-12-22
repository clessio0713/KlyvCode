"""Realtà aumentata: trova un marker ArUco, calcola posizione e orientamento della camera
(solvePnP) e disegna un cubo virtuale appoggiato sul marker.
Uso: python ar_cubo.py [foto_con_marker]
Senza argomenti crea una scena di prova con un marker in prospettiva.
Nota: senza calibrazione si usa una camera stimata (focale = larghezza dell'immagine)."""
import os, sys
import cv2
import numpy as np

OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "risultati")
os.makedirs(OUT, exist_ok=True)
diz = cv2.aruco.getPredefinedDictionary(cv2.aruco.DICT_4X4_50)

if len(sys.argv) > 1:
    img = cv2.imdecode(np.fromfile(sys.argv[1], np.uint8), cv2.IMREAD_COLOR)
else:  # marker stampato su un foglio visto di sbieco
    m = cv2.copyMakeBorder(cv2.aruco.generateImageMarker(diz, 7, 200), 30, 30, 30, 30, cv2.BORDER_CONSTANT, value=255)
    img = np.full((480, 640, 3), 120, np.uint8)
    src = np.float32([[0, 0], [259, 0], [259, 259], [0, 259]])
    dst = np.float32([[230, 160], [430, 180], [450, 380], [200, 360]])
    foglio = cv2.warpPerspective(cv2.cvtColor(m, cv2.COLOR_GRAY2BGR), cv2.getPerspectiveTransform(src, dst), (640, 480), borderValue=(0, 0, 0))
    maschera = cv2.warpPerspective(np.full((260, 260), 255, np.uint8), cv2.getPerspectiveTransform(src, dst), (640, 480))
    img[maschera > 0] = foglio[maschera > 0]

angoli, ids, _ = cv2.aruco.ArucoDetector(diz).detectMarkers(img)
if ids is None:
    sys.exit("Nessun marker trovato: usa un marker 4x4 (genera con ar_genera_marker.py).")
h, w = img.shape[:2]
K = np.array([[w, 0, w / 2], [0, w, h / 2], [0, 0, 1]], np.float64)  # camera stimata
lato = 1.0
oggetto = np.array([[-lato / 2, lato / 2, 0], [lato / 2, lato / 2, 0], [lato / 2, -lato / 2, 0], [-lato / 2, -lato / 2, 0]], np.float32)
for c, i in zip(angoli, ids.ravel()):
    ok, rvec, tvec = cv2.solvePnP(oggetto, c.reshape(4, 2), K, None, flags=cv2.SOLVEPNP_IPPE_SQUARE)
    cubo = np.float32([[x, y, z] for z in (0, lato) for x, y in [(-.5, .5), (.5, .5), (.5, -.5), (-.5, -.5)]])
    p = cv2.projectPoints(cubo, rvec, tvec, K, None)[0].reshape(-1, 2).astype(int)
    cv2.drawContours(img, [p[:4]], -1, (0, 200, 0), -1)
    for a, b in [(0, 4), (1, 5), (2, 6), (3, 7)]:
        cv2.line(img, tuple(p[a]), tuple(p[b]), (255, 120, 0), 3)
    cv2.drawContours(img, [p[4:]], -1, (0, 0, 255), 3)
    print("marker", int(i), "distanza stimata (in lati del marker):", round(float(np.linalg.norm(tvec)), 2))
cv2.imencode(".png", img)[1].tofile(os.path.join(OUT, "ar_cubo.png"))
