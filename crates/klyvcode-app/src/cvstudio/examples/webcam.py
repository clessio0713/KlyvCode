"""Anteprima della webcam con i bordi in tempo reale. Premi Q per uscire.
Serve una webcam collegata; apre una finestra (non funziona su un computer senza schermo).
Uso: python webcam.py [numero_webcam]"""
import sys
import cv2

cam = cv2.VideoCapture(int(sys.argv[1]) if len(sys.argv) > 1 else 0)
if not cam.isOpened():
    sys.exit("Nessuna webcam trovata (o è usata da un altro programma).")
while True:
    ok, f = cam.read()
    if not ok:
        break
    bordi = cv2.Canny(cv2.cvtColor(f, cv2.COLOR_BGR2GRAY), 80, 160)
    cv2.imshow("Webcam (Q per uscire)", f)
    cv2.imshow("Bordi", bordi)
    if cv2.waitKey(1) & 0xFF in (ord("q"), ord("Q")):
        break
cam.release()
cv2.destroyAllWindows()
