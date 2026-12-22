"""Istogramma dei colori e equalizzazione (migliora il contrasto di un'immagine scura).
Uso: python istogramma.py [immagine]
Risultato: risultati/istogramma.png, risultati/equalizzata.png"""
import os, sys
import cv2
import numpy as np

OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "risultati")
os.makedirs(OUT, exist_ok=True)

if len(sys.argv) > 1:
    img = cv2.imdecode(np.fromfile(sys.argv[1], np.uint8), cv2.IMREAD_COLOR)
else:  # immagine scura e poco contrastata
    img = (np.random.default_rng(1).normal(60, 15, (300, 400, 3)).clip(0, 255)).astype(np.uint8)

grafico = np.full((256, 512, 3), 255, np.uint8)
for canale, colore in enumerate([(255, 0, 0), (0, 160, 0), (0, 0, 255)]):
    h = cv2.calcHist([img], [canale], None, [256], [0, 256]).ravel()
    h = h / h.max() * 250
    for x in range(255):
        cv2.line(grafico, (x * 2, 255 - int(h[x])), ((x + 1) * 2, 255 - int(h[x + 1])), colore, 1)
cv2.imencode(".png", grafico)[1].tofile(os.path.join(OUT, "istogramma.png"))
ycc = cv2.cvtColor(img, cv2.COLOR_BGR2YCrCb)
ycc[:, :, 0] = cv2.equalizeHist(ycc[:, :, 0])
cv2.imencode(".png", cv2.cvtColor(ycc, cv2.COLOR_YCrCb2BGR))[1].tofile(os.path.join(OUT, "equalizzata.png"))
print("luminosità media prima:", round(float(img.mean()), 1), "dopo:", round(float(cv2.cvtColor(ycc, cv2.COLOR_YCrCb2BGR).mean()), 1))
