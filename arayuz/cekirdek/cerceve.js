// Uygulamanın çerçevesi: modülleri otomatik yükler, sol menüyü kurar, ekranlar arasında geçirir, sonuçları kayda yazar.
import { $, adet, depo, h, koy, simge } from './oge.js';
import { alan, bildir, kutucuk } from './bilesen.js';
import { bilgi, kapat as ipucuKapat } from './bilgi.js';
import { ALANLAR, ONEM, alanEtiketi, saglikPuani, say } from './bulgular.js';
import { cagir, izinAl } from './cagri.js';
import { gecmis } from './gecmis.js';
import { yut } from './hatalar.js';

const pencere = window.__TAURI__.window.getCurrentWindow();
const moduller = [], acilan = new Map();
let acikModul = null, katalog = null;

/* ---------- Kayıt ---------- */
const kayitlar = gecmis(depo.al('yoksay', {})), dinleyen = new Set();
const yenilendi = () => { ozetCiz(); for (const f of dinleyen) f(); };
async function kaydet(modul, { hedef, ozet, sure, bulgular, toplam_satir }) {
  const k = await cagir('cekirdek', 'kayit_ekle', {
    modul, hedef, ozet, sure: Math.round(sure ?? 0),
    ...(toplam_satir ? { toplam_satir } : {}),
    ...(bulgular && { bulgular: bulgular.slice(0, 2000) }),
  });
  kayitlar.ekle(k); yenilendi();
}
async function kayitSil() { await cagir('cekirdek', 'kayit_sil'); kayitlar.sil(); yenilendi(); }
function yoksay(iz, neden) { depo.yaz('yoksay', kayitlar.yoksay(iz, neden)); yenilendi(); }
function toplamSatirTahmin() {
  const satirlar = kayitlar.hepsi().map((x) => x.toplam_satir || 0).filter((n) => n > 0);
  return satirlar.length ? Math.max(...satirlar) : 2500;
}
function ozetCiz() {
  const acikListe = kayitlar.acik();
  const s = say(acikListe);
  const puan = saglikPuani(acikListe, toplamSatirTahmin());
  const sinif = puan >= 85 ? 'r-iyi' : puan >= 60 ? 'r-orta' : 'r-kritik';
  koy($('ozet'), kayitlar.hepsi().length ? [
    'Sağlık: ', h('b', { className: sinif }, `${puan}/100`),
    ' · ', h('b', { className: s.kesin ? 'r-kritik' : 'r-iyi' }, `${adet(s.kesin)} kesin`),
    ' · ', h('b', { className: s.inceleme ? 'r-orta' : 'soluk' }, `${adet(s.inceleme)} radar`),
  ] : 'Denetime hazır');
}

/* ---------- Modül takımı ---------- */
function takim(m) {
  return {
    id: m.id,
    cagir: (is, veri, secenek) => cagir(m.id, is, veri, secenek),
    exeYolu: () => cagir('cekirdek', 'exe_yolu'),
    rontgen: (klasor) => cagir('cekirdek', 'rontgen', klasor),
    projeKararlar: (klasor) => cagir('cekirdek', 'proje_kararlar', klasor),
    projeKararEkle: (veri) => cagir('cekirdek', 'proje_karar_ekle', veri),
    projeKararSil: (klasor, indeks) => cagir('cekirdek', 'proje_karar_sil', { klasor, indeks }),
    klasorSec: () => cagir('cekirdek', 'klasor_sec'),
    dosyaSec: () => cagir('cekirdek', 'dosya_sec'),
    dosyaYaz: (ad, icerik) => cagir('cekirdek', 'dosya_yaz', { ad, icerik }),
    izinAl,
    alan: (ad, etiket, giris, secenek) => alan(etiket, m.alanlar?.[ad], giris, secenek),
    kutucuk: (ad, etiket, secili, degisince) => kutucuk(etiket, m.alanlar?.[ad], secili, degisince),
    bilgi: (ad, etiket) => bilgi(etiket, m.alanlar?.[ad]),
    kaydet: (k) => kaydet(m.id, k).catch((e) => bildir(e.message, true)),
    kayit: {
      hepsi: kayitlar.hepsi,
      acik: kayitlar.acik,
      yoksayilan: kayitlar.yoksayilan,
      yoksay,
      dinle: (f) => dinleyen.add(f),
      sil: kayitSil,
      modulAdi: (id) => moduller.find((x) => x.id === id)?.ad ?? id,
    },
    kurallar: () => katalog ??= cagir('cekirdek', 'kurallar'),
    ac,
    moduller: () => moduller.map(({ id, ad }) => ({ id, ad })),
    tamDenetimler: () => moduller.filter((x) => x.tamDenetim).flatMap((x) => [x.tamDenetim].flat().map((d) => {
      const { girdi, calistir } = d, onun = takim(x);
      return {
        id: x.id,
        ad: x.ad,
        girdi,
        calistir: async (g, secenek) => { const s = await calistir(onun, g, secenek); await kaydet(x.id, s); return s; },
      };
    })),
    raporTablolari: () => Promise.all(moduller.filter((x) => x.rapor).map((x) => x.rapor(takim(x)))),
    durum(metin) { m.durum = metin; if (acikModul === m) $('durum').textContent = metin; },
    hedef(metin) { m.hedef = metin; baslikYaz(); },
    al: (k, yoksa) => depo.al(`${m.id}:${k}`, yoksa),
    yaz: (k, v) => depo.yaz(`${m.id}:${k}`, v),
    isTusu(metin, is, { hata = (e) => bildir(e.message, e.kod !== 'iptal'), kucuk = false } = {}) {
      let durdurucu = null;
      const b = h('button', { type: 'button', className: `tus ana ${kucuk ? 'kucuk' : ''}`, onclick: () => durdurucu ? dur() : basla() }, metin);
      const dur = () => { durdurucu.abort(); b.textContent = 'Duruyor'; };
      async function basla() {
        if (durdurucu) return;
        const d = durdurucu = new AbortController(); b.textContent = 'Durdur'; b.setAttribute('aria-busy', 'true'); suruyor(m, 1);
        try { await is(d.signal); } catch (e) { if (!e.kod) console.error(e); hata(e); } finally { durdurucu = null; b.textContent = metin; b.removeAttribute('aria-busy'); suruyor(m, -1); }
      }
      return Object.assign(b, { basla, dur: () => durdurucu && dur(), mesgul: () => !!durdurucu });
    },
  };
}
function suruyor(m, n) { m.is = (m.is ?? 0) + n; m.satir.classList.toggle('suruyor', m.is > 0); }

/* ---------- Ekranlar ---------- */
const alanlarEtiket = (l = []) => l.length > 4
  ? h('span', { className: 'kod', title: l.map((k) => `${k} ${ALANLAR[k]?.ad ?? ''}`).join('\n') }, l.length === 10 ? '10 ALAN' : `${l[0]} +${l.length - 1}`)
  : l.map(alanEtiketi);
const baslikYaz = () => { if (acikModul) $('sekme').textContent = [acikModul.ad, acikModul.hedef].filter(Boolean).join(' · '); };

export function ac(id, veri) {
  const m = moduller.find((x) => x.id === id) ?? moduller[0];
  if (!m || (m === acikModul && veri === undefined)) return;
  ipucuKapat();
  if (!acilan.has(m)) {
    const { ust = [], govde, acilinca, gelen } = m.ekran(takim(m));
    govde.classList.add('ekran');
    acilan.set(m, {
      ust: h('div', { className: 'ust-ic' }, h('div', { className: 'ust-ad' }, m.ad, bilgi(m.ad, m.bilgi), alanlarEtiket(m.bilgi.alan)), h('div', { className: 'dik' }), ust),
      govde, acilinca, gelen,
    });
    $('ust').append(acilan.get(m).ust); $('sahne').append(govde);
  }
  acikModul = m;
  for (const [x, e] of acilan) { e.ust.hidden = e.govde.hidden = x !== m; x.satir.classList.toggle('secili', x === m); }
  for (const x of moduller) { x.satir.classList.toggle('secili', x === m); x.satir.firstChild.toggleAttribute('aria-current', x === m); }
  baslikYaz(); $('durum').textContent = m.durum ?? 'Hazır'; depo.yaz('modul', m.id);
  acilan.get(m).acilinca?.();
  if (veri !== undefined) acilan.get(m).gelen?.(veri);
}

function menuKur() {
  let grup = null;
  const satirlar = moduller.map((m) => {
    m.satir = h('div', { className: 'menu-satir' }, h('button', { type: 'button', title: m.ad, onclick: () => ac(m.id) }, simge(m.simge), h('span', {}, m.ad)), bilgi(m.ad, m.bilgi));
    const g = Math.floor(m.sira / 10), cizgi = grup !== null && g !== grup && h('div', { className: 'menu-cizgi' });
    grup = g; return [cizgi, m.satir];
  });
  koy($('menu'), ...satirlar);
}

/* ---------- Açılış ---------- */
const adim = (metin, oran) => { cagir('cekirdek', 'acilis', [metin, oran]).catch(() => {}); };
const acilisBitti = () => cagir('cekirdek', 'acilis_bitti').catch(() => {});

async function basla() {
  $('winMin').onclick = () => pencere.minimize();
  $('winMax').onclick = () => pencere.toggleMaximize();
  $('winClose').onclick = () => pencere.close();
  for (const o of ['dragover', 'drop']) document.addEventListener(o, (e) => e.preventDefault());
  document.addEventListener('contextmenu', (e) => { if (!e.target.closest('input, textarea') && !String(getSelection())) e.preventDefault(); });

  await bekleyeniKur().catch(yut);

  const adlar = await cagir('cekirdek', 'moduller');
  await Promise.all(adlar.map(async (id) => {
    try {
      const m = (await import(`/${id}/modul.js`)).default;
      if (m.stil) document.head.append(h('link', { rel: 'stylesheet', href: `/${id}/${m.stil}` }));
      moduller.push({ sira: 99, ...m, id }); adim(`${m.ad} modülü`, 0.16 + 0.56 * moduller.length / Math.max(1, adlar.length));
    } catch (e) { console.error(id, e); bildir(`${id} modülü açılamadı: ${e.message}`, true); }
  }));
  moduller.sort((a, b) => a.sira - b.sira || a.ad.localeCompare(b.ad, 'tr'));
  menuKur();
  const kurallar = await cagir('cekirdek', 'kurallar'); adim(`${kurallar.length} mühendislik kuralı`, 0.80);
  const eski = await cagir('cekirdek', 'kayitlar'); for (const k of eski) kayitlar.ekle(k); adim(eski.length ? `Denetim kaydı (${eski.length})` : 'Denetim kaydı hazır', 0.90); ozetCiz();
  ac(depo.al('modul')); adim('Çalışma ekranı hazırlanıyor', 0.96);
  await acilisBitti();
  guncelle().catch(yut);
}

let dokunuldu = false;
for (const o of ['pointerdown', 'keydown', 'wheel']) addEventListener(o, () => { dokunuldu = true; }, { passive: true, capture: true, once: true });
let bakis;
const guncellemeyeBak = () => bakis ??= cagir('cekirdek', 'guncelleme_hazirla').finally(() => { bakis = undefined; });

async function bekleyeniKur() {
  if (!await cagir('cekirdek', 'guncelleme_bekliyor')) return;
  adim('Güncellemeye bakılıyor', 0.06);
  if (await Promise.race([guncellemeyeBak(), new Promise((r) => setTimeout(r, 5000, false))])) {
    adim('Güncelleme kuruluyor', 0.11);
    await cagir('cekirdek', 'guncelle');
  }
}

async function guncelle() {
  if (!await guncellemeyeBak() || dokunuldu || moduller.some((m) => m.is > 0)) return;
  const kutu = h('dialog', { 'aria-label': 'Güncelleniyor', oncancel: (e) => e.preventDefault() },
    h('form', {}, h('h2', {}, 'Code Workbench güncelleniyor'), h('p', {}, 'Birkaç saniye sürer, sonra kendiliğinden açılır.')));
  document.body.append(kutu); kutu.showModal();
  try { await cagir('cekirdek', 'guncelle'); } catch (e) { kutu.remove(); throw e; }
}

basla().catch((e) => { console.error(e); acilisBitti(); bildir('Uygulama tam açılamadı: ' + e.message, true); });
