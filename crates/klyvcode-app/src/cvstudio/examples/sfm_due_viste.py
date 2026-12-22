"""Visione 3D (Structure from Motion a due viste): dalle corrispondenze tra due immagini
stima il movimento della camera (matrice essenziale) e ricostruisce i punti 3D (triangolazione).
Uso: python sfm_due_viste.py [foto1 foto2]   (due foto della stessa scena da punti diversi)
Senza argomenti usa una scena sintetica e confronta il risultato con la verità.
Risultato: risultati/nuvola.ply (si apre con MeshLab, Blender, CloudCompare)."""
import os, sys
import cv2
import numpy as np

OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "risultati")
os.makedirs(OUT, exist_ok=True)
K = np.array([[800, 0, 320], [0, 800, 240], [0, 0, 1]], np.float64)

if len(sys.argv) > 2:
    leggi = lambda p: cv2.imdecode(np.fromfile(p, np.uint8), cv2.IMREAD_GRAYSCALE)
    a, b = leggi(sys.argv[1]), leggi(sys.argv[2])
    K[0, 2], K[1, 2] = a.shape[1] / 2, a.shape[0] / 2
    K[0, 0] = K[1, 1] = a.shape[1]  # stima senza calibrazione
    sift = cv2.SIFT_create(3000)
    ka, da = sift.detectAndCompute(a, None)
    kb, db = sift.detectAndCompute(b, None)
    buoni = [m for m, n in cv2.BFMatcher().knnMatch(da, db, k=2) if m.distance < 0.75 * n.distance]
    p1 = np.float64([ka[m.queryIdx].pt for m in buoni])
    p2 = np.float64([kb[m.trainIdx].pt for m in buoni])
    vero = None
else:
    rng = np.random.default_rng(0)
    vero = np.column_stack([rng.uniform(-1, 1, 200), rng.uniform(-1, 1, 200), rng.uniform(4, 8, 200)])
    R_vero, _ = cv2.Rodrigues(np.array([0.0, 0.15, 0.0]))
    t_vero = np.array([[-1.0], [0.0], [0.1]])
    proietta = lambda X, R, t: (lambda q: q[:, :2] / q[:, 2:])((K @ (R @ X.T + t)).T)
    p1 = proietta(vero, np.eye(3), np.zeros((3, 1))) + rng.normal(0, 0.3, (200, 2))
    p2 = proietta(vero, R_vero, t_vero) + rng.normal(0, 0.3, (200, 2))

E, ok = cv2.findEssentialMat(p1, p2, K, cv2.RANSAC, 0.999, 1.0)
_, R, t, ok = cv2.recoverPose(E, p1, p2, K, mask=ok)
sel = ok.ravel() > 0
P1 = K @ np.hstack([np.eye(3), np.zeros((3, 1))])
P2 = K @ np.hstack([R, t])
X = cv2.triangulatePoints(P1, P2, p1[sel].T, p2[sel].T)
X = (X[:3] / X[3]).T
print("corrispondenze usate:", int(sel.sum()), "punti 3D:", len(X))
print("rotazione stimata (gradi):", np.round(np.degrees(cv2.Rodrigues(R)[0].ravel()), 2))
if vero is not None:  # la scala in due viste non è nota: si confronta la forma dopo aver allineato la scala
    Y = vero[sel]
    s = np.linalg.norm(Y - Y.mean(0)) / np.linalg.norm(X - X.mean(0))
    err = np.linalg.norm((X - X.mean(0)) * s - (Y - Y.mean(0)), axis=1).mean()
    print("errore medio della forma rispetto alla verità: %.3f unità" % err)
with open(os.path.join(OUT, "nuvola.ply"), "w") as f:
    f.write("ply\nformat ascii 1.0\nelement vertex %d\nproperty float x\nproperty float y\nproperty float z\nend_header\n" % len(X))
    for x, y, z in X:
        f.write("%f %f %f\n" % (x, y, z))
print("scritto nuvola.ply")
