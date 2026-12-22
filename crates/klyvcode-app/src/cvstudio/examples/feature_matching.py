"""Feature matching con ORB: trova la stessa scena in due immagini e calcola l'omografia.
Uso: python feature_matching.py [immagine1 immagine2]
Senza argomenti la seconda immagine è la prima ruotata e rimpicciolita.
Risultato: risultati/corrispondenze.png"""
import os, sys
import cv2
import numpy as np

OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "risultati")
os.makedirs(OUT, exist_ok=True)
leggi = lambda p: cv2.imdecode(np.fromfile(p, np.uint8), cv2.IMREAD_GRAYSCALE)

if len(sys.argv) > 2:
    a, b = leggi(sys.argv[1]), leggi(sys.argv[2])
else:
    rng = np.random.default_rng(7)
    a = np.zeros((400, 400), np.uint8)
    for _ in range(40):  # scena con molti angoli
        x, y = rng.integers(0, 360, 2)
        cv2.rectangle(a, (int(x), int(y)), (int(x + rng.integers(10, 40)), int(y + rng.integers(10, 40))), int(rng.integers(80, 255)), -1)
    m = cv2.getRotationMatrix2D((200, 200), 25, 0.8)
    b = cv2.warpAffine(a, m, (400, 400))

orb = cv2.ORB_create(1000)
ka, da = orb.detectAndCompute(a, None)
kb, db = orb.detectAndCompute(b, None)
coppie = sorted(cv2.BFMatcher(cv2.NORM_HAMMING, crossCheck=True).match(da, db), key=lambda m: m.distance)[:80]
print("punti:", len(ka), len(kb), "corrispondenze:", len(coppie))
if len(coppie) >= 4:
    pa = np.float32([ka[m.queryIdx].pt for m in coppie])
    pb = np.float32([kb[m.trainIdx].pt for m in coppie])
    H, buoni = cv2.findHomography(pa, pb, cv2.RANSAC, 5.0)
    print("corrispondenze coerenti (RANSAC):", int(buoni.sum()))
vis = cv2.drawMatches(a, ka, b, kb, coppie[:40], None, flags=cv2.DrawMatchesFlags_NOT_DRAW_SINGLE_POINTS)
cv2.imencode(".png", vis)[1].tofile(os.path.join(OUT, "corrispondenze.png"))
