"""Tracciamento di un oggetto generico con MeanShift (colore), su un video autorizzato.
Uso: python tracciamento.py [video x y larghezza altezza]
Senza argomenti usa un video di prova con una palla che rimbalza.
Risultato: risultati/tracciamento.mp4 e la traiettoria stampata."""
import os, sys
import cv2
import numpy as np

OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "risultati")
os.makedirs(OUT, exist_ok=True)
if len(sys.argv) > 5:
    ingresso, finestra = sys.argv[1], tuple(int(v) for v in sys.argv[2:6])
else:
    ingresso, finestra = os.path.join(OUT, "palla.mp4"), (20, 100, 40, 40)
    w = cv2.VideoWriter(ingresso, cv2.VideoWriter_fourcc(*"mp4v"), 20, (320, 240))
    x, y, vx, vy = 40, 120, 6, 4
    for _ in range(80):
        f = np.full((240, 320, 3), (60, 40, 30), np.uint8)
        cv2.circle(f, (x, y), 18, (40, 60, 230), -1)
        w.write(f)
        x, y = x + vx, y + vy
        if not 20 < x < 300: vx = -vx
        if not 20 < y < 220: vy = -vy
    w.release()

cap = cv2.VideoCapture(ingresso)
ok, f = cap.read()
x, y, cw, ch = finestra
hsv = cv2.cvtColor(f[y:y + ch, x:x + cw], cv2.COLOR_BGR2HSV)
modello = cv2.calcHist([hsv], [0], cv2.inRange(hsv, (0, 60, 32), (180, 255, 255)), [180], [0, 180])
cv2.normalize(modello, modello, 0, 255, cv2.NORM_MINMAX)
fps = cap.get(cv2.CAP_PROP_FPS) or 25
uscita = cv2.VideoWriter(os.path.join(OUT, "tracciamento.mp4"), cv2.VideoWriter_fourcc(*"mp4v"), fps, (f.shape[1], f.shape[0]))
criteri, traiettoria = (cv2.TERM_CRITERIA_EPS | cv2.TERM_CRITERIA_COUNT, 10, 1), []
while ok:
    prob = cv2.calcBackProject([cv2.cvtColor(f, cv2.COLOR_BGR2HSV)], [0], modello, [0, 180], 1)
    _, finestra = cv2.meanShift(prob, finestra, criteri)
    x, y, cw, ch = finestra
    traiettoria.append((x + cw // 2, y + ch // 2))
    cv2.rectangle(f, (x, y), (x + cw, y + ch), (0, 255, 0), 2)
    uscita.write(f)
    ok, f = cap.read()
uscita.release()
print("fotogrammi tracciati:", len(traiettoria), "prime posizioni:", traiettoria[:5])
