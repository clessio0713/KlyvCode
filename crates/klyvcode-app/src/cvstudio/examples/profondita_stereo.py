"""Stima della profondità da una coppia stereo (StereoSGBM): più chiaro = più vicino.
Uso: python profondita_stereo.py [sinistra destra]   (immagini già rettificate)
Senza argomenti crea una coppia sintetica con tre piani a distanze diverse.
Risultato: risultati/disparita.png"""
import os, sys
import cv2
import numpy as np

OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "risultati")
os.makedirs(OUT, exist_ok=True)
if len(sys.argv) > 2:
    leggi = lambda p: cv2.imdecode(np.fromfile(p, np.uint8), cv2.IMREAD_GRAYSCALE)
    sx, dx = leggi(sys.argv[1]), leggi(sys.argv[2])
else:
    rng = np.random.default_rng(5)
    trama = cv2.GaussianBlur((rng.random((300, 460)) * 255).astype(np.uint8), (3, 3), 0)
    sx = trama[:, 30:430].copy()
    dx = sx.copy()
    for (y0, y1, d) in [(0, 300, 8), (60, 240, 20), (110, 190, 32)]:  # sfondo, piano medio, piano vicino
        dx[y0:y1, 100:300] = trama[y0:y1, 30 + 100 + d:30 + 300 + d]
sgbm = cv2.StereoSGBM_create(minDisparity=0, numDisparities=64, blockSize=7, P1=8 * 49, P2=32 * 49, uniquenessRatio=10)
disp = sgbm.compute(sx, dx).astype(np.float32) / 16.0
vis = cv2.applyColorMap(cv2.normalize(disp, None, 0, 255, cv2.NORM_MINMAX).astype(np.uint8), cv2.COLORMAP_INFERNO)
cv2.imencode(".png", vis)[1].tofile(os.path.join(OUT, "disparita.png"))
centro = disp[140:160, 190:210]
print("disparità al centro (pixel):", round(float(np.median(centro[centro > 0])), 1) if (centro > 0).any() else "n/d")
