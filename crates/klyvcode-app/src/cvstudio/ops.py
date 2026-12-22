# KlyvCode Computer Vision Studio: operazioni su immagini e video con OpenCV.
# Riceve una richiesta JSON su stdin e stampa una risposta JSON su stdout.
# Non modifica mai il file di origine: ogni risultato è un file NUOVO nella cartella indicata.
import base64, json, os, sys

def reply(obj):
    sys.stdout.write(json.dumps(obj))
    sys.stdout.flush()

def fail(msg):
    reply({"ok": False, "error": msg})
    sys.exit(0)

try:
    import cv2
    import numpy as np
except Exception as e:  # OpenCV assente o rotto
    fail("OpenCV non disponibile: %s" % e)

req = json.loads(sys.stdin.read() or "{}")
op = req.get("op", "")
P = req.get("params", {}) or {}

def num(k, d):
    try:
        return float(P.get(k, d))
    except (TypeError, ValueError):
        fail("parametro «%s» non valido" % k)

def unique(path):
    base, ext = os.path.splitext(path)
    n, out = 2, path
    while os.path.exists(out):
        out = "%s-%d%s" % (base, n, ext)
        n += 1
    return out

IMG_EXT = (".png", ".jpg", ".jpeg", ".bmp", ".webp", ".tif", ".tiff")

def out_path(src, tag, ext=None):
    d = req.get("out_dir") or os.path.dirname(src)
    stem, e = os.path.splitext(os.path.basename(src))
    return unique(os.path.join(d, "%s-%s%s" % (stem, tag, ext or (e if e.lower() in IMG_EXT else ".png"))))

def preview(img):
    h, w = img.shape[:2]
    s = min(1.0, 900.0 / max(h, w))
    if s < 1.0:
        img = cv2.resize(img, (int(w * s), int(h * s)), interpolation=cv2.INTER_AREA)
    ok, buf = cv2.imencode(".jpg", img, [cv2.IMWRITE_JPEG_QUALITY, 85])
    return base64.b64encode(buf.tobytes()).decode("ascii") if ok else ""

def load(path):
    if not path or not os.path.isfile(path):
        fail("file non trovato: %s" % path)
    # imdecode: funziona anche con percorsi non ASCII su Windows
    img = cv2.imdecode(np.fromfile(path, dtype=np.uint8), cv2.IMREAD_COLOR)
    if img is None:
        fail("non è un'immagine che OpenCV sa leggere: %s" % path)
    return img

def save(img, path):
    ext = os.path.splitext(path)[1] or ".png"
    ok, buf = cv2.imencode(ext, img)
    if not ok:
        fail("salvataggio non riuscito nel formato %s" % ext)
    buf.tofile(path)

def done(img, src, tag, extra=None, ext=None):
    path = out_path(src, tag, ext)
    save(img, path)
    h, w = img.shape[:2]
    reply({"ok": True, "out": path, "w": w, "h": h, "preview": preview(img), "extra": extra or {}})

if op == "check":
    reply({"ok": True, "opencv": cv2.__version__, "numpy": np.__version__, "aruco": hasattr(cv2, "aruco"),
           "python": sys.version.split()[0]})
    sys.exit(0)

src = req.get("src", "")

if op.startswith("video_"):
    if not os.path.isfile(src):
        fail("file non trovato: %s" % src)
    cap = cv2.VideoCapture(src)
    if not cap.isOpened():
        fail("video non leggibile: %s" % src)
    fps = cap.get(cv2.CAP_PROP_FPS) or 25.0
    w, h = int(cap.get(cv2.CAP_PROP_FRAME_WIDTH)), int(cap.get(cv2.CAP_PROP_FRAME_HEIGHT))
    total = int(cap.get(cv2.CAP_PROP_FRAME_COUNT))
    limit = int(num("max_frames", 3000))
    if op == "video_info":
        ok, first = cap.read()
        reply({"ok": True, "w": w, "h": h, "fps": round(fps, 2), "frames": total,
               "secs": round(total / fps, 2) if fps else 0, "preview": preview(first) if ok else ""})
    elif op == "video_motion":
        thr = num("threshold", 25)
        min_area = num("min_area", 0.002) * w * h
        prev, events, n, last = None, [], 0, None
        while n < limit:
            ok, f = cap.read()
            if not ok:
                break
            g = cv2.GaussianBlur(cv2.cvtColor(f, cv2.COLOR_BGR2GRAY), (21, 21), 0)
            if prev is not None:
                m = cv2.threshold(cv2.absdiff(prev, g), thr, 255, cv2.THRESH_BINARY)[1]
                if cv2.countNonZero(m) >= min_area:
                    t = n / fps
                    if last is not None and t - last[1] <= 0.5:
                        last[1] = t
                    else:
                        last = [t, t]
                        events.append(last)
            prev, n = g, n + 1
        reply({"ok": True, "frames": n, "fps": round(fps, 2),
               "segments": [{"from": round(a, 2), "to": round(b, 2)} for a, b in events]})
    elif op == "video_export":
        kind = P.get("filter", "gray")
        if kind not in ("gray", "edges", "blur"):
            fail("filtro video sconosciuto: %s" % kind)
        path = out_path(src, kind, ".mp4")
        wr = cv2.VideoWriter(path, cv2.VideoWriter_fourcc(*"mp4v"), fps, (w, h))
        if not wr.isOpened():
            fail("questa installazione di OpenCV non sa scrivere video MP4")
        n = 0
        while n < limit:
            ok, f = cap.read()
            if not ok:
                break
            if kind == "gray":
                f = cv2.cvtColor(cv2.cvtColor(f, cv2.COLOR_BGR2GRAY), cv2.COLOR_GRAY2BGR)
            elif kind == "edges":
                f = cv2.cvtColor(cv2.Canny(f, 80, 160), cv2.COLOR_GRAY2BGR)
            else:
                f = cv2.GaussianBlur(f, (15, 15), 0)
            wr.write(f)
            n += 1
        wr.release()
        reply({"ok": True, "out": path, "frames": n})
    else:
        fail("operazione video sconosciuta: %s" % op)
    sys.exit(0)

img = load(src)
h, w = img.shape[:2]

if op == "info":
    reply({"ok": True, "w": w, "h": h, "channels": 1 if img.ndim == 2 else img.shape[2],
           "bytes": os.path.getsize(src), "preview": preview(img)})
elif op == "resize":
    s = num("scale", 0)
    nw, nh = (int(w * s), int(h * s)) if s > 0 else (int(num("w", w)), int(num("h", h)))
    if nw < 1 or nh < 1 or nw > 20000 or nh > 20000:
        fail("dimensioni non valide")
    done(cv2.resize(img, (nw, nh), interpolation=cv2.INTER_AREA if nw < w else cv2.INTER_CUBIC), src, "%dx%d" % (nw, nh))
elif op == "crop":
    x, y, cw, ch = int(num("x", 0)), int(num("y", 0)), int(num("w", w)), int(num("h", h))
    if x < 0 or y < 0 or cw < 1 or ch < 1 or x + cw > w or y + ch > h:
        fail("il ritaglio esce dall'immagine (%dx%d)" % (w, h))
    done(img[y:y + ch, x:x + cw], src, "ritaglio")
elif op == "gray":
    done(cv2.cvtColor(img, cv2.COLOR_BGR2GRAY), src, "grigi")
elif op == "bright":
    done(cv2.convertScaleAbs(img, alpha=num("contrast", 1.2), beta=num("brightness", 20)), src, "luminosita")
elif op == "blur":
    k = int(num("k", 9)) | 1
    done(cv2.GaussianBlur(img, (k, k), 0), src, "sfocata")
elif op == "sharpen":
    done(cv2.filter2D(img, -1, np.array([[0, -1, 0], [-1, 5, -1], [0, -1, 0]])), src, "nitida")
elif op == "edges":
    done(cv2.Canny(img, num("t1", 80), num("t2", 160)), src, "bordi")
elif op == "threshold":
    g = cv2.cvtColor(img, cv2.COLOR_BGR2GRAY)
    t, b = cv2.threshold(g, 0, 255, cv2.THRESH_BINARY + cv2.THRESH_OTSU)
    done(b, src, "soglia", {"soglia_otsu": t})
elif op in ("contours", "shapes"):
    g = cv2.cvtColor(img, cv2.COLOR_BGR2GRAY)
    b = cv2.threshold(cv2.GaussianBlur(g, (5, 5), 0), 0, 255, cv2.THRESH_BINARY + cv2.THRESH_OTSU)[1]
    if cv2.countNonZero(b) > b.size / 2:  # sfondo chiaro: si invertono gli oggetti
        b = 255 - b
    cs = [c for c in cv2.findContours(b, cv2.RETR_EXTERNAL, cv2.CHAIN_APPROX_SIMPLE)[0] if cv2.contourArea(c) > 0.0005 * w * h]
    out, found = img.copy(), []
    for c in cs:
        cv2.drawContours(out, [c], -1, (0, 140, 255), 2)
        if op == "shapes":
            a = cv2.approxPolyDP(c, 0.03 * cv2.arcLength(c, True), True)
            name = {3: "triangolo", 4: "quadrilatero", 5: "pentagono", 6: "esagono"}.get(len(a), "cerchio" if len(a) > 7 else "poligono")
            x, y, bw, bh = cv2.boundingRect(c)
            cv2.putText(out, name, (x, max(12, y - 6)), cv2.FONT_HERSHEY_SIMPLEX, 0.5, (255, 255, 255), 3)
            cv2.putText(out, name, (x, max(12, y - 6)), cv2.FONT_HERSHEY_SIMPLEX, 0.5, (0, 0, 0), 1)
            found.append(name)
    done(out, src, "forme" if op == "shapes" else "contorni", {"oggetti": len(cs), "forme": found})
elif op == "rotate":
    a = num("deg", 90)
    m = cv2.getRotationMatrix2D((w / 2, h / 2), a, 1.0)
    cos, sin = abs(m[0, 0]), abs(m[0, 1])
    nw, nh = int(h * sin + w * cos), int(h * cos + w * sin)
    m[0, 2] += nw / 2 - w / 2
    m[1, 2] += nh / 2 - h / 2
    done(cv2.warpAffine(img, m, (nw, nh)), src, "ruotata")
elif op == "flip":
    done(cv2.flip(img, int(num("mode", 1))), src, "specchio")
elif op == "histogram":
    bins = 32
    hist = {n: [int(v) for v in cv2.calcHist([img], [i], None, [bins], [0, 256]).ravel()] for i, n in enumerate("bgr")}
    chart = np.full((200, 512, 3), 255, np.uint8)
    top = max(max(v) for v in hist.values()) or 1
    for n, col in zip("bgr", ((255, 0, 0), (0, 160, 0), (0, 0, 255))):
        pts = np.array([[int(k * 511 / (bins - 1)), 199 - int(v * 190 / top)] for k, v in enumerate(hist[n])], np.int32)
        cv2.polylines(chart, [pts], False, col, 2)
    done(chart, src, "istogramma", {"blu": hist["b"], "verde": hist["g"], "rosso": hist["r"]}, ".png")
elif op == "compare":
    other = load(req.get("src2", ""))
    if other.shape != img.shape:
        other = cv2.resize(other, (w, h), interpolation=cv2.INTER_AREA)
    diff = cv2.cvtColor(cv2.absdiff(img, other), cv2.COLOR_BGR2GRAY)
    psnr = cv2.PSNR(img, other)
    changed = float(np.count_nonzero(diff > 20)) / (w * h)
    vis = cv2.addWeighted(img, 0.4, cv2.applyColorMap(cv2.convertScaleAbs(diff, alpha=4), cv2.COLORMAP_JET), 0.6, 0)
    done(vis, src, "differenze", {"psnr": round(psnr, 2) if psnr < 300 else "identiche",
                                  "pixel_diversi_percento": round(changed * 100, 2)})
elif op == "convert":
    fmt = str(P.get("format", "png")).lower()
    if fmt not in ("png", "jpg", "webp", "bmp", "tif"):
        fail("formato non supportato: %s" % fmt)
    done(img, src, "convertita", ext="." + fmt)
elif op == "markers":
    if not hasattr(cv2, "aruco"):
        fail("questa installazione di OpenCV non ha il modulo aruco (installa opencv-contrib-python)")
    det = cv2.aruco.ArucoDetector(cv2.aruco.getPredefinedDictionary(cv2.aruco.DICT_4X4_50))
    corners, ids, _ = det.detectMarkers(img)
    out = img.copy()
    if ids is not None:
        cv2.aruco.drawDetectedMarkers(out, corners, ids)
    done(out, src, "marker", {"marker": [] if ids is None else [int(i) for i in ids.ravel()]})
else:
    fail("operazione sconosciuta: %s" % op)
