// Bulguların ortak dili: önem sırası, iki katmanlı güven (Kesin vs İnceleme Radarı), 10 alan,
// KLOC-normalizeli sağlık puanı ve Donanım/Bağlamsal öğrenme ayrıntı bölmesi.
import { h } from './oge.js';
import { bilgiSatiri, serit } from './bilesen.js';

export const ONEM = { kritik: ['Kritik', 0], yuksek: ['Yüksek', 1], orta: ['Orta', 2], dusuk: ['Düşük', 3], bilgi: ['Bilgi', 4], gecti: ['Geçti', 5] };
export const GUVEN = { kesin: ['Kesin', 0], inceleme: ['Radar', 1] };
export const ROL_AD = {
  sunucu: 'Sunucu / API',
  onyuz: 'Ön Yüz / UI',
  'arac-betik': 'Araç / Betik',
  'grafik-oyun': 'Grafik / Oyun',
  cekirdek: 'Çekirdek',
  test: 'Test',
  canli: 'Canlı Ölçüm',
};

export const ALANLAR = {
  MEM: { ad: 'Bellek, RAM & GC', ne: 'heap şişmesi, GC duraklaması, stack-vs-heap, LOH (>85KB), dispose edilmeyen kaynaklar ve bellek sızıntıları.' },
  ASY: { ad: 'Async & Eşzamanlılık', ne: 'deadlock, thread-pool boğulması, async void, döngü içi await, timeout/cancellation eksikliği ve bloklayıcı I/O.' },
  ALG: { ad: 'Algoritma & Karmaşıklık', ne: 'dinamik O(n^2)/O(n^3) döngüler, döngüde doğrusal arama (Set/Map yerine dizi), döngüde Regex derleme ve gereksiz kopyalama.' },
  STR: { ad: 'Depolama & Veritabanı', ne: 'ham JSON yazma çökme riski, SQLite WAL eksikliği, N+1 sorgular, SELECT *, limitsiz sorgu ve transaction eksikliği.' },
  CLD: { ad: 'Bulut & Dayanıklılık', ne: 'geçici diske veri yazma, bulut/kalıcı depolama eksikliği, SIGTERM zarif kapanış ve fail-fast başlangıç doğrulaması.' },
  API: { ad: 'API Yük & Performans', ne: 'çoklu endpoint stres testi, p95/p99 gecikme, 5xx/timeout hata oranı, rate limit ve yük altında RAM/CPU davranışı.' },
  ARC: { ad: 'Mimari & Kod Sağlığı', ne: 'aşırı büyük dosya/fonksiyonlar, gerçek akış iç içeliği, dairesel bağımlılıklar ve yutulan hata blokları.' },
  OBS: { ad: 'Gözlemlenebilirlik', ne: 'yapılandırılmamış log gürültüsü, /health uç noktası eksikliği ve canlı süreç/handle/thread telemetrisi.' },
  PKG: { ad: 'Paket & Derleme Hijyeni', ne: 'lockfile eksikliği, sabitsiz sürümler, şişkin/eski paketler, büyük dosyalar ve derleme optimizasyonları.' },
  TST: { ad: 'Test & Kalite Kapısı', ne: 'test altyapısı, linter/format ayarları, CI/pre-commit kapıları ve AI bağlamsal AI doğrulama akışı.' },
};

export const onemEtiketi = (o) => h('span', { className: `onem ${o}` }, ONEM[o]?.[0] ?? o);
export const guvenEtiketi = (g) => {
  const k = g === 'inceleme' ? 'inceleme' : 'kesin';
  return h('span', {
    className: `guven ${k}`,
    title: k === 'kesin' ? 'Yüksek güvenli deterministik mühendislik bulgusu' : 'Bağlama bağlı inceleme radarı — kodun niyetini ve veri sınırını kontrol et',
  }, k === 'kesin' ? 'Kesin' : 'Radar');
};
export const rolEtiketi = (r) => r ? h('span', { className: 'rol-etiket' }, ROL_AD[r] ?? r) : null;
export const alanEtiketi = (k) => h('span', { className: 'kod', title: ALANLAR[k]?.ad ?? k }, k);
export const puanYaz = (p) => p ? p.toLocaleString('tr-TR', { minimumFractionDigits: 1 }) : '';
export const oncelikli = (l) => [...l].sort((a, b) =>
  (GUVEN[a.guven]?.[1] ?? 0) - (GUVEN[b.guven]?.[1] ?? 0)
  || (ONEM[a.onem]?.[1] ?? 9) - (ONEM[b.onem]?.[1] ?? 9)
  || (b.puan ?? 0) - (a.puan ?? 0));
export const say = (l) => l.reduce((s, b) => {
  if (b.onem in s) s[b.onem]++;
  if (b.guven === 'inceleme') s.inceleme++; else s.kesin++;
  return s;
}, { kritik: 0, yuksek: 0, orta: 0, dusuk: 0, bilgi: 0, kesin: 0, inceleme: 0 });

/// KLOC-normalizeli, iki katmanlı (Kesin 1.0x vs Radar 0.22x) asimptotik sağlık puanı (Rust `rontgen::saglik_hesapla` ile birebir).
export function saglikPuani(l, toplamSatir = 2500) {
  const kloc = Math.max(1.0, Math.max(250, toplamSatir || 2500) / 1000.0);
  const olcek = Math.sqrt(kloc);
  let ceza = 0;
  for (const b of l) {
    const taban = b.onem === 'kritik' ? 14 : b.onem === 'yuksek' ? 6 : b.onem === 'orta' ? 2.2 : b.onem === 'dusuk' ? 0.7 : 0;
    const carpan = b.guven === 'inceleme' ? 0.22 : 1.0;
    ceza += taban * carpan;
  }
  if (ceza === 0) return 100;
  return Math.max(5, Math.min(99, Math.round(100 * Math.exp(-(ceza / olcek) / 42))));
}

export function onemSeridi(l, ek = []) {
  const s = say(l);
  return serit([
    ['Kesin Hata', s.kesin, s.kesin ? 'r-kritik' : 'r-iyi'],
    ['İnceleme Radarı', s.inceleme, s.inceleme ? 'r-orta' : 'r-iyi'],
    ...['kritik', 'yuksek', 'orta'].map((o) => [ONEM[o][0], s[o], 'r-' + o]),
    ...ek,
  ]);
}

export const SUTUN = {
  guven: { ad: 'Katman', en: 64, al: (b) => GUVEN[b.guven]?.[1] ?? 0, ciz: (b) => guvenEtiketi(b.guven) },
  onem: { ad: 'Önem', en: 68, al: (b) => ONEM[b.onem]?.[1] ?? 9, ciz: (b) => onemEtiketi(b.onem) },
  puan: { ad: 'Etki', en: 46, sayi: true, al: (b) => b.puan, ciz: (b) => puanYaz(b.puan) },
  alan: { ad: 'Alan', en: 52, al: (b) => b.alan, ciz: (b) => alanEtiketi(b.alan) },
  baslik: { ad: 'Bulgu', oran: 1.5, enAz: 190, al: (b) => b.baslik },
  yer: { ad: 'Yer', oran: 1.3, enAz: 150, al: (b) => b.satir ? `${b.yer}:${b.satir}` : b.yer },
};

export function bulguAyrintisi(b, ...ek) {
  return h('div', { className: 'ayrinti' },
    h('div', { className: 'etiketler' },
      guvenEtiketi(b.guven),
      onemEtiketi(b.onem),
      b.alan && alanEtiketi(b.alan),
      b.rol && rolEtiketi(b.rol),
      b.standart && h('span', { className: 'onem bilgi' }, b.standart),
    ),
    h('h2', {}, b.baslik),
    b.en_baslik && h('div', { className: 'en-alt mono' }, b.en_baslik),
    ek,
    b.kanit && h('div', {}, h('h3', {}, 'Kanıt / Satır'), h('pre', { className: 'kanit' }, b.kanit)),
    b.donanim && h('div', { className: 'ogren-kutu' },
      h('h3', {}, 'CPU / RAM / OS Altında Ne Oluyor?'),
      h('p', {}, b.donanim),
    ),
    (b.ornek_kotu || b.ornek_iyi) && h('div', { className: 'kod-kiyas' },
      b.ornek_kotu && h('div', { className: 'kiyas-kart kotu' }, h('h3', {}, 'Kötü Kod'), h('pre', {}, b.ornek_kotu)),
      b.ornek_iyi && h('div', { className: 'kiyas-kart iyi' }, h('h3', {}, 'Doğru Yaklaşım'), h('pre', {}, b.ornek_iyi)),
    ),
    b.istisna_notu && h('div', { className: 'istisna-kutu' },
      h('h3', {}, 'Bağlam & İstisna Notu'),
      h('p', {}, b.istisna_notu),
    ),
    h('div', {}, h('h3', {}, 'Özet & Çözüm'), h('p', {}, `${b.anlam} ${b.cozum}`)),
    h('div', {},
      bilgiSatiri('Yer', b.satir ? `${b.yer}:${b.satir}` : b.yer),
      b.rol && bilgiSatiri('Dosya rolü', ROL_AD[b.rol] ?? b.rol),
      b.alan && bilgiSatiri('Mühendislik alanı', `${b.alan} · ${ALANLAR[b.alan]?.ad ?? ''}`),
      b.standart && bilgiSatiri('Referans rehber', b.standart),
      b.puan > 0 && bilgiSatiri('Etki puanı', `${puanYaz(b.puan)} / 10 (${ONEM[b.onem]?.[0]?.toLocaleLowerCase('tr') ?? b.onem})`),
      b.kural && bilgiSatiri('Kural kodu', b.kural),
    ),
  );
}
