"""Genera marker ArUco da stampare per la realtà aumentata (dizionario 4x4, id 0-49).
Uso: python ar_genera_marker.py [id ...]
Risultato: risultati/marker_<id>.png (stampali con un bordo bianco)."""
import os, sys
import cv2
import numpy as np

OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "risultati")
os.makedirs(OUT, exist_ok=True)
diz = cv2.aruco.getPredefinedDictionary(cv2.aruco.DICT_4X4_50)
for i in [int(v) for v in sys.argv[1:]] or [0, 1, 2, 3]:
    m = cv2.copyMakeBorder(cv2.aruco.generateImageMarker(diz, i, 400), 40, 40, 40, 40, cv2.BORDER_CONSTANT, value=255)
    cv2.imencode(".png", m)[1].tofile(os.path.join(OUT, "marker_%d.png" % i))
    print("scritto marker_%d.png" % i)
