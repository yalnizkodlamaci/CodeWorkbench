"""Üst alandaki derin gece mavisi -> elektrik mor sahneyi ve açılış kartını çizer:
    python araclar/ust-gorsel.py
Referans renk paleti: derin gece laciverti (#07041c) -> kraliyet mavisi (#22146e) -> elektrik mor (#6d3bff / #a78bfa) + hafif camgöbeği parıltı.
Çıktılar:
  - arayuz/ust.webp (2560x88 @ 2x)
  - cekirdek/acilis.png (540x320 @ 2x = 1080x640)
"""
from pathlib import Path
import numpy as np
from PIL import Image, ImageDraw, ImageFilter, ImageFont

KOK = Path(__file__).resolve().parent.parent
YAZI = 'C:/Windows/Fonts/consola.ttf'
YAZI_KALIN = 'C:/Windows/Fonts/consolab.ttf'
BASLIK_YAZI = 'C:/Windows/Fonts/trebucbd.ttf'
ALT_YAZI = 'C:/Windows/Fonts/trebuc.ttf'

KOD = '''readonly record struct Fiyat(decimal Deger, long Zaman);
using var bag = await db.OpenAsync(cancellationToken);
PRAGMA journal_mode = WAL; PRAGMA busy_timeout = 5000;
const set = new Set(idler); // O(1) arama, O(n^2) yerine
await Promise.all(parcalar.map(p => isle(p, { signal: AbortSignal.timeout(5000) })));
var havuz = ArrayPool<byte>.Shared.Rent(4096); try { ... } finally { havuz.Return(); }
process.on('SIGTERM', () => sunucu.close(() => veritabani.close()));
const tmp = `${hedef}.tmp`; fs.writeFileSync(tmp, veri); fs.renameSync(tmp, hedef);
Span<char> tampon = stackalloc char[128]; // sıfır heap ayırma
IHttpClientFactory.CreateClient("api")  // soket tükenmez
GC Gen0: 1.2ms  Gen1: 0.4ms  Gen2: 0  LOH: 0 KB  Heap: 42.8 MB
p50: 8.4ms  p95: 24.1ms  p99: 41.7ms  RPS: 1,840  Hata: 0.00%
SELECT id, ad, durum FROM siparis WHERE hesap = ? ORDER BY id DESC LIMIT 50
fn tara_bellek(yapi: &str) -> Vec<Bulgu> { // stack & sıfır kopya
await Task.WhenAll(gorevler).WaitAsync(TimeSpan.FromSeconds(10));
0x0040 0x0080 0x1000 0x2000 0x4096 0x85000 LOH-GUARD WAL-SYNC'''.split('\n')


def bulanik(d, r):
    return np.asarray(
        Image.fromarray(np.uint8(np.clip(d, 0, 1) * 255)).filter(ImageFilter.GaussianBlur(r)),
        dtype=np.float32,
    ) / 255


def gurultu(R, W, H, katman):
    t = np.zeros((H, W), np.float32)
    for n in range(katman):
        k = 2 ** n
        ham = R.random((max(2, 2 * k), max(4, int(W / H * 2 * k))), dtype=np.float32)
        t += np.asarray(Image.fromarray(ham).resize((W, H), Image.BICUBIC)) / (2 ** n)
    t -= t.min()
    return t / max(t.max(), 1e-6)


def tuval(W, H):
    i = Image.new('L', (W, H), 0)
    return i, ImageDraw.Draw(i)


def dizi(i):
    return np.asarray(i, dtype=np.float32) / 255


def ag(R, W, H, adet, uzak, en, parlak):
    i, c = tuval(W, H)
    n = np.stack([R.uniform(-80, W + 80, adet), R.uniform(-70, H + 70, adet)], 1)
    for a in range(adet):
        d = np.hypot(*(n[a + 1:] - n[a]).T)
        for b in np.nonzero(d < uzak)[0]:
            c.line([tuple(n[a]), tuple(n[a + 1 + b])], fill=int(255 * parlak * (1 - d[b] / uzak)), width=en)
        r = R.uniform(1.3, 3.6)
        c.ellipse([n[a][0] - r, n[a][1] - r, n[a][0] + r, n[a][1] + r], fill=int(255 * min(1, parlak * 1.8)))
    return dizi(i)


def izgaralar(W, H, adim=44):
    """İnce mimari mühendislik ızgarası"""
    i, c = tuval(W, H)
    for x in range(0, W, adim):
        c.line([(x, 0), (x, H)], fill=48, width=1)
    for y in range(0, H, adim):
        c.line([(0, y), (W, y)], fill=48, width=1)
    return dizi(i)


def kod_satirlari(R, W, H, boyut=12):
    i, c = tuval(W, H)
    y = ImageFont.truetype(YAZI, boyut)
    x = -100
    satir_boy = boyut + 2
    while x < W:
        en, n = int(R.integers(320, 560)), int(R.integers(0, len(KOD)))
        for s in range(-1, H // satir_boy + 2):
            if R.random() < 0.34:
                continue
            m = KOD[(n + s) % len(KOD)].strip()[: int(R.integers(20, 76))]
            c.text((x + int(R.integers(0, 5)) * 20, 3 + s * satir_boy), m, font=y, fill=int(255 * R.uniform(0.22, 0.72)))
        x += en + int(R.integers(40, 220))
    return dizi(i)


def ikili_satirlari(R, W, H, CX):
    i, c = tuval(W, H)
    for _ in range(34):
        boy = int(R.choice([14, 16, 20], p=[0.45, 0.35, 0.2]))
        m = ''.join(R.choice(['0', '1'], int(R.integers(10, 32))))
        c.text((int(R.integers(-80, W)), int(R.integers(-4, H - 10))), m, font=ImageFont.truetype(YAZI_KALIN, boy), fill=int(255 * R.uniform(0.24, 0.72)))
    for dx, y, boy, adet, p in [
        (-580, 94, 17, 24, 0.60), (-710, 118, 21, 26, 0.84), (-600, 144, 17, 30, 0.54),
        (110, 108, 21, 34, 0.94), (210, 86, 15, 34, 0.62), (170, 136, 19, 32, 0.72),
        (-250, 32, 17, 30, 0.46), (-210, 56, 21, 26, 0.52), (440, 38, 17, 28, 0.48),
    ]:
        if 0 <= y < H:
            c.text((CX + dx, y), ''.join(R.choice(['0', '1'], adet)), font=ImageFont.truetype(YAZI_KALIN, boy), fill=int(255 * p))
    return dizi(i)


def renklendir_mor_mavi(R, d, vurgu_mavi):
    """Derin gece indigo -> kraliyet mavisi -> elektrik mor -> parlak lavanta/camgöbeği geçişi."""
    x = [0.0, 0.12, 0.32, 0.56, 0.78, 0.96, 1.12]
    # Derin mor-lacivert baz haritası (referans görselin paleti)
    r = np.interp(d, x, [2, 14, 42, 92, 146, 198, 238])
    g = np.interp(d, x, [2, 10, 26, 54, 104, 168, 224])
    b = np.interp(d, x, [10, 44, 118, 206, 250, 255, 255])
    # Solda & düğümlerde elektrik kraliyet mavisi / camgöbeği ışık katmanı
    r = np.clip(r - vurgu_mavi * 34, 0, 255)
    g = np.clip(g + vurgu_mavi * 52, 0, 255)
    b = np.clip(b + vurgu_mavi * 44, 0, 255)
    rgb = np.stack([r, g, b], -1) + R.random((*d.shape, 1)) - 0.5
    return Image.fromarray(np.uint8(np.clip(rgb, 0, 255)))


def ust_ciz():
    EN, BOY, KAT = 2560, 88, 2
    W, H = EN * KAT, BOY * KAT
    CX = W // 2
    R = np.random.default_rng(2026)
    yy, xx = np.mgrid[0:H, 0:W].astype(np.float32)

    duman = gurultu(R, W, H, 6)
    isik = np.exp(-(((xx - CX) / 860) ** 2 + ((yy - H * 1.08) / (H * 0.88)) ** 2))
    sol_mavi = np.exp(-(((xx - (CX - 720)) / 680) ** 2 + ((yy - H * 0.65) / (H * 0.95)) ** 2))
    sag_mor = np.exp(-(((xx - (CX + 620)) / 740) ** 2 + ((yy - H * 0.55) / (H * 0.9)) ** 2))

    d = duman ** 2.1 * (0.14 + 0.28 * np.exp(-((xx - CX) / 1050) ** 2)) + isik * (0.24 + 0.30 * duman) + 0.16 * sol_mavi + 0.14 * sag_mor
    for _ in range(14):
        x, y, r = R.uniform(0, W), R.uniform(-30, H + 30), R.uniform(90, 340)
        d += R.uniform(0.05, 0.15) * np.exp(-(((xx - x) / r) ** 2 + ((yy - y) / (r * 0.42)) ** 2))

    d += 0.14 * izgaralar(W, H, 48)
    ag1 = bulanik(ag(R, W, H, 260, 250, 4, 0.62), 5)
    ag2 = bulanik(ag(R, W, H, 130, 330, 2, 0.60), 1.1)
    d += 0.62 * ag1 + 0.56 * ag2

    k = bulanik(kod_satirlari(R, W, H, 12), 0.55)
    d += 0.72 * k + 0.34 * bulanik(k, 6)
    b = ikili_satirlari(R, W, H, CX)
    d += 0.58 * bulanik(b, 0.45) + 0.42 * bulanik(b, 5)

    d *= 1 - 0.055 * (np.arange(H)[:, None] % 4 < 1)
    kenar = np.clip(np.minimum(xx, W - xx) / 680, 0, 1) ** 0.75
    d *= kenar
    d = np.clip(d, 0, 1.12) + R.normal(0, 0.004, d.shape).astype(np.float32)

    vurgu_mavi = (sol_mavi * 0.75 + ag2 * 0.55) * kenar
    return renklendir_mor_mavi(R, d, vurgu_mavi)


def acilis_ciz():
    """540x320 @ 2x = 1080x640 yükleme penceresi zemini."""
    W, H = 1080, 640
    R = np.random.default_rng(7070)
    yy, xx = np.mgrid[0:H, 0:W].astype(np.float32)

    duman = gurultu(R, W, H, 5)
    isik = np.exp(-(((xx - W * 0.38) / 480) ** 2 + ((yy - 150) / 210) ** 2))
    mavi = np.exp(-(((xx - W * 0.76) / 360) ** 2 + ((yy - 130) / 180) ** 2))

    d = duman ** 2.0 * 0.24 + isik * (0.34 + 0.28 * duman) + mavi * 0.22
    d += 0.14 * izgaralar(W, H, 40)
    ag1 = bulanik(ag(R, W, H, 110, 190, 3, 0.58), 3.2)
    ag2 = bulanik(ag(R, W, H, 65, 230, 2, 0.55), 0.9)
    d += 0.52 * ag1 + 0.48 * ag2
    k = bulanik(kod_satirlari(R, W, H, 15), 0.5)
    d += 0.58 * k + 0.28 * bulanik(k, 5)

    # Üst yarısı parlak elektrik mor-indigo, alt yarısı tamamen siyah (#030208) açılış satırları için
    dikey_maske = np.clip(1.0 - (yy - 190) / 195.0, 0.0, 1.0) ** 1.45
    d *= dikey_maske
    d = np.clip(d, 0, 1.1)
    im = renklendir_mor_mavi(R, d, (mavi * 0.7 + ag2 * 0.45) * dikey_maske).convert('RGBA')

    # İnce üst çerçeve ve ışık çizgisi
    c = ImageDraw.Draw(im)
    c.rectangle([0, 0, W - 1, H - 1], outline=(118, 86, 255, 110), width=2)
    c.line([(0, 1), (W, 1)], fill=(167, 139, 250, 150), width=2)

    # Simgeyi yerleştir
    icon_yol = KOK / 'icons' / 'icon.png'
    if icon_yol.exists():
        simge = Image.open(icon_yol).convert('RGBA').resize((136, 136), Image.LANCZOS)
        im.alpha_composite(simge, (60, 82))

    # Başlık ve alt yazı arkasında okunurluk için yumuşak koyu perde
    perde = Image.new('RGBA', (W, H), (0, 0, 0, 0))
    pc = ImageDraw.Draw(perde)
    pc.rounded_rectangle([198, 72, 920, 224], radius=24, fill=(4, 2, 14, 155))
    perde = perde.filter(ImageFilter.GaussianBlur(18))
    im = Image.alpha_composite(im, perde)
    c = ImageDraw.Draw(im)

    # Başlık ve alt yazı (gölgeli, keskin)
    f_bas = ImageFont.truetype(BASLIK_YAZI, 60)
    f_alt = ImageFont.truetype(ALT_YAZI, 25)
    c.text((226, 98), 'Code Workbench', font=f_bas, fill=(0, 0, 0, 210))
    c.text((224, 95), 'Code Workbench', font=f_bas, fill=(248, 246, 255, 255))
    c.text((230, 176), 'Yazılım mühendisliği, performans ve kalite tezgâhı', font=f_alt, fill=(0, 0, 0, 190))
    c.text((228, 174), 'Yazılım mühendisliği, performans ve kalite tezgâhı', font=f_alt, fill=(214, 206, 246, 250))

    return im.convert('RGB')


if __name__ == '__main__':
    ust_hedef = KOK / 'arayuz' / 'ust.webp'
    ust_hedef.parent.mkdir(parents=True, exist_ok=True)
    ust_ciz().save(ust_hedef, quality=88, method=6)
    print(f'{ust_hedef} ({ust_hedef.stat().st_size // 1024} KB)')

    acilis_hedef = KOK / 'cekirdek' / 'acilis.png'
    acilis_hedef.parent.mkdir(parents=True, exist_ok=True)
    acilis_ciz().save(acilis_hedef, optimize=True)
    print(f'{acilis_hedef} ({acilis_hedef.stat().st_size // 1024} KB)')
