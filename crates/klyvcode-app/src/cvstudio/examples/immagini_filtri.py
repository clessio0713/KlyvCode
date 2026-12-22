"""Filtri di base su un'immagine: grigi, sfocatura, bordi (Canny), soglia automatica (Otsu).
Uso: python immagini_filtri.py [immagine]   (senza argomenti usa un'immagine generata)
Risultato: i file nella cartella «risultati» accanto a questo programma."""
import os, sys
import cv2
import numpy as np

OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "risultati")
os.makedirs(OUT, exist_ok=True)

def salva(nome, img):
    cv2.imencode(".png", img)[1].tofile(os.path.join(OUT, nome))  # funziona anche con percorsi non ASCII
    print("scritto", nome)

def immagine_di_prova():
    img = np.full((360, 480, 3), 235, np.uint8)
    cv2.circle(img, (120, 120), 70, (40, 90, 220), -1)
    cv2.rectangle(img, (250, 60), (420, 200), (60, 170, 60), -1)
    cv2.putText(img, "KlyvCode", (110, 300), cv2.FONT_HERSHEY_SIMPLEX, 1.6, (30, 30, 30), 3)
    return img

img = cv2.imdecode(np.fromfile(sys.argv[1], np.uint8), cv2.IMREAD_COLOR) if len(sys.argv) > 1 else immagine_di_prova()
grigi = cv2.cvtColor(img, cv2.COLOR_BGR2GRAY)
salva("originale.png", img)
salva("grigi.png", grigi)
salva("sfocata.png", cv2.GaussianBlur(img, (15, 15), 0))
salva("bordi.png", cv2.Canny(grigi, 80, 160))
soglia, bianco_nero = cv2.threshold(grigi, 0, 255, cv2.THRESH_BINARY + cv2.THRESH_OTSU)
salva("soglia.png", bianco_nero)
print("soglia scelta da Otsu:", soglia)
