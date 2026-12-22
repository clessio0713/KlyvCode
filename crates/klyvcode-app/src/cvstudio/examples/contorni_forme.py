"""Riconoscimento di forme geometriche con i contorni: triangoli, quadrilateri, cerchi.
Uso: python contorni_forme.py [immagine]
Risultato: risultati/forme.png con il nome di ogni forma."""
import os, sys
import cv2
import numpy as np

OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "risultati")
os.makedirs(OUT, exist_ok=True)

if len(sys.argv) > 1:
    img = cv2.imdecode(np.fromfile(sys.argv[1], np.uint8), cv2.IMREAD_COLOR)
else:
    img = np.full((400, 600, 3), 255, np.uint8)
    cv2.fillPoly(img, [np.array([[80, 320], [180, 120], [280, 320]])], (200, 80, 40))
    cv2.rectangle(img, (330, 120), (520, 300), (40, 160, 40), -1)
    cv2.circle(img, (460, 60), 40, (40, 40, 200), -1)

grigi = cv2.cvtColor(img, cv2.COLOR_BGR2GRAY)
_, bn = cv2.threshold(grigi, 0, 255, cv2.THRESH_BINARY_INV + cv2.THRESH_OTSU)
contorni, _ = cv2.findContours(bn, cv2.RETR_EXTERNAL, cv2.CHAIN_APPROX_SIMPLE)
conta = {}
for c in contorni:
    if cv2.contourArea(c) < 100:
        continue
    vertici = len(cv2.approxPolyDP(c, 0.03 * cv2.arcLength(c, True), True))
    nome = {3: "triangolo", 4: "quadrilatero"}.get(vertici, "cerchio" if vertici > 7 else "poligono")
    conta[nome] = conta.get(nome, 0) + 1
    x, y, _, _ = cv2.boundingRect(c)
    cv2.drawContours(img, [c], -1, (0, 140, 255), 3)
    cv2.putText(img, nome, (x, max(15, y - 8)), cv2.FONT_HERSHEY_SIMPLEX, 0.6, (0, 0, 0), 2)
cv2.imencode(".png", img)[1].tofile(os.path.join(OUT, "forme.png"))
print("forme trovate:", conta)
