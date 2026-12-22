"""Rilevamento del movimento in un video (differenza tra fotogrammi).
Uso: python video_movimento.py [video]
Senza argomenti crea un video di prova con un quadrato che si muove.
Risultato: risultati/movimento.mp4 con le zone in movimento riquadrate."""
import os, sys
import cv2
import numpy as np

OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "risultati")
os.makedirs(OUT, exist_ok=True)
ingresso = sys.argv[1] if len(sys.argv) > 1 else os.path.join(OUT, "prova.mp4")
if len(sys.argv) == 1:  # video di prova: fermo per 1 s, poi un quadrato attraversa la scena
    w = cv2.VideoWriter(ingresso, cv2.VideoWriter_fourcc(*"mp4v"), 20, (320, 240))
    for i in range(60):
        f = np.full((240, 320, 3), 40, np.uint8)
        if i >= 20:
            x = (i - 20) * 7
            cv2.rectangle(f, (x, 100), (x + 40, 140), (0, 200, 255), -1)
        w.write(f)
    w.release()

cap = cv2.VideoCapture(ingresso)
fps = cap.get(cv2.CAP_PROP_FPS) or 25
dim = (int(cap.get(cv2.CAP_PROP_FRAME_WIDTH)), int(cap.get(cv2.CAP_PROP_FRAME_HEIGHT)))
uscita = cv2.VideoWriter(os.path.join(OUT, "movimento.mp4"), cv2.VideoWriter_fourcc(*"mp4v"), fps, dim)
prima, n, con_movimento = None, 0, []
while True:
    ok, f = cap.read()
    if not ok:
        break
    g = cv2.GaussianBlur(cv2.cvtColor(f, cv2.COLOR_BGR2GRAY), (21, 21), 0)
    if prima is not None:
        diff = cv2.dilate(cv2.threshold(cv2.absdiff(prima, g), 25, 255, cv2.THRESH_BINARY)[1], None, iterations=2)
        for c in cv2.findContours(diff, cv2.RETR_EXTERNAL, cv2.CHAIN_APPROX_SIMPLE)[0]:
            if cv2.contourArea(c) > 200:
                x, y, cw, ch = cv2.boundingRect(c)
                cv2.rectangle(f, (x, y), (x + cw, y + ch), (0, 0, 255), 2)
                con_movimento.append(n)
    uscita.write(f)
    prima, n = g, n + 1
uscita.release()
sec = sorted(set(con_movimento))
print("fotogrammi:", n, "con movimento:", len(sec))
if sec:
    print("movimento da %.2f s a %.2f s" % (sec[0] / fps, sec[-1] / fps))
