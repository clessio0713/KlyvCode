"""Segmentazione per colore con k-means: divide l'immagine in K zone di colore simile.
Uso: python segmentazione.py [immagine] [K]
Risultato: risultati/segmentata.png"""
import os, sys
import cv2
import numpy as np

OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "risultati")
os.makedirs(OUT, exist_ok=True)

if len(sys.argv) > 1:
    img = cv2.imdecode(np.fromfile(sys.argv[1], np.uint8), cv2.IMREAD_COLOR)
else:
    img = np.zeros((300, 400, 3), np.uint8)
    img[:, :200] = (180, 120, 40)
    img[:, 200:] = (40, 180, 220)
    cv2.circle(img, (200, 150), 80, (60, 60, 200), -1)
    img = cv2.add(img, np.random.default_rng(3).integers(0, 40, img.shape, dtype=np.uint8))
K = int(sys.argv[2]) if len(sys.argv) > 2 else 3
pixel = img.reshape(-1, 3).astype(np.float32)
_, etichette, centri = cv2.kmeans(pixel, K, None, (cv2.TERM_CRITERIA_EPS + cv2.TERM_CRITERIA_MAX_ITER, 20, 1.0), 3, cv2.KMEANS_PP_CENTERS)
seg = centri.astype(np.uint8)[etichette.ravel()].reshape(img.shape)
cv2.imencode(".png", np.hstack([img, seg]))[1].tofile(os.path.join(OUT, "segmentata.png"))
for i, c in enumerate(centri.astype(int)):
    print("zona", i, "colore BGR", tuple(int(v) for v in c), "pixel", int((etichette == i).sum()))
