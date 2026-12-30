// Klasör tarayan statik mühendislik modüllerinin ortak ekranı (v2: İki katmanlı Güven süzgeci + Proje Karar Hafızası).
import { adet, h, klasorYolu, koy, sure } from './oge.js';
import { bildir, bolucu, bosDurum, giris, hataDurumu, kucukTus, kutucuk, pano, parcali, secim, tus } from './bilesen.js';
import { ALANLAR, ONEM, SUTUN, bulguAyrintisi, onemSeridi, say } from './bulgular.js';
import { metinKutusu } from './metin.js';
import { tablo } from './tablo.js';

export const TARAMA_ALANLARI = {
  gitignore: { ne: '.gitignore içindeki derleme ve bağımlılık dosyalarını atlar.', sonuc: 'Üretilen build klasörlerini de denetlemek istersen kapatabilirsin.' },
  testler: { ne: 'Test ve örnek dosyalarını taramaya dahil eder. Varsayılan olarak yalnızca üretim koduna bakılır.' },
  guven: { ne: 'Kesin Hata (deterministik üretim hatası) ile İnceleme Radarı (kodun niyetine göre karar verilecek şüpheli) katmanını ayırır.' },
  onem: { ne: 'Yalnızca seçilen önem düzeyindeki bulguları gösterir. Önem, etki puanından (0–10) belirlenir.', sonuc: 'Kritik 9+, Yüksek 7–8,9, Orta 4–6,9, Düşük 4 altı.' },
  kural: { ne: 'Yalnızca seçilen mühendislik kuralını gösterir.' },
  ara: { ne: 'Dosya yolu, kural başlığı veya kod satırına göre süzer.' },
};

const ozeti = (d) => {
  const s = say(d.bulgular);
  return `${adet(d.bulgular.length)} bulgu (${adet(s.kesin)} kesin, ${adet(s.inceleme)} radar)`;
};

function kararSor(b) {
  return new Promise((r) => {
    const neden = giris({ placeholder: 'Somut kod kanıtı yaz (ör. Sabit 16x16x16 voxel chunk veya süreç ömürlü heartbeat)' });
    const d = h('dialog', { 'aria-label': 'Projeye Mühendislik Kararı Kaydet' },
      h('form', { method: 'dialog' },
        h('h2', {}, 'Bilinçli Karar -> .codeworkbench.json'),
        h('p', {}, `${b.baslik}\n${b.yer}${b.satir ? ':' + b.satir : ''} (${b.kural})\n\nQ2 Kuralı: "Muhtemelen zararsız" gibi tahmini ifadeler yerine kodda gördüğün somut sınırı/ömür kanıtını yaz.`),
        h('div', { className: 'alan' }, h('label', { className: 'alan-ust' }, 'Somut Mühendislik Gerekçesi (en az 8 karakter)'), neden),
        h('div', { className: 'son' }, tus('Vazgeç', () => d.close('')), h('button', { className: 'tus ana', value: 'evet' }, 'Projeye Kaydet')),
      ));
    d.addEventListener('close', () => { r(d.returnValue === 'evet' ? neden.value.trim() : null); d.remove(); });
    document.body.append(d); d.showModal(); neden.focus();
  });
}

export const taramaDenetimi = {
  girdi: 'klasor',
  calistir: async (k, { klasor }, secenek) => {
    const d = await k.cagir('tara', { klasor, bolumler: [], testler: false, gitignore: true }, secenek);
    return { hedef: klasor, ozet: ozeti(d), sure: d.sure, bulgular: d.bulgular, toplam_satir: d.toplam_satir, bakilan: `${adet(d.taranan)} dosya` };
  },
};

export function taramaEkrani(k, { bolumler, sutun = 'Kod', bos, dosyaYok = 'Taranacak uygun kaynak dosya bulunamadı' }) {
  let son = null, gosterilen = null;
  const klasor = giris({ placeholder: 'C:\\Projeler\\uygulamam', value: k.al('klasor', ''), onkeydown: (e) => { if (e.key === 'Enter') tara.basla(); } });
  const sec = tus('Klasör seç', async () => { const y = await k.klasorSec(); if (y) { klasor.value = y; tara.basla(); } });
  const kutular = bolumler.map(([b, ad, bilgi]) => { const e = kutucuk(ad, bilgi, k.al('b:' + b, true), (v) => k.yaz('b:' + b, v)); e.bolum = b; return e; });
  const testler = k.kutucuk('testler', 'Test dosyaları', k.al('testler', false), (v) => k.yaz('testler', v));
  const gitignore = k.kutucuk('gitignore', '.gitignore\'a uy', k.al('gitignore', true), (v) => k.yaz('gitignore', v));
  const serit = h('div'), sagUst = h('div', { className: 'kaydir kaplar' }), kod = metinKutusu('Dosyanın ilgili bölümü'), kodP = pano(sutun, { esnek: false }, kod.el);

  const t = tablo({
    ad: 'Bulgular', secince: ayrinti, bos: bosDurum(bos.baslik, bos.metin),
    sutunlar: [SUTUN.guven, SUTUN.onem, SUTUN.puan, SUTUN.alan, SUTUN.baslik, { ...SUTUN.yer, ad: 'Dosya ve satır' }, { ad: sutun, oran: 1.7, enAz: 170, mono: true, al: (b) => b.kanit.split('\n').pop() }],
  });
  const guven = parcali('Katman', [['hepsi', 'Tümü'], ['kesin', 'Kesin'], ['inceleme', 'Radar']], 'hepsi', listele);
  const onem = parcali('Önem', [['hepsi', 'Tümü'], ...['kritik', 'yuksek', 'orta', 'dusuk'].map((o) => [o, ONEM[o][0]])], 'hepsi', listele);
  const kural = secim([['', 'Bütün kurallar']], '', { stil: { width: '170px' }, 'aria-label': 'Kural türü', onchange: listele });
  const ara = giris({ placeholder: 'Ara', 'aria-label': 'Ara', oninput: listele, stil: { width: '108px' } }), sayac = h('span', { className: 'soluk sayac' });

  function listele() {
    const a = ara.value.trim().toLocaleLowerCase('tr');
    const g = guven.deger();
    const l = (son?.bulgular ?? []).filter((b) =>
      (g === 'hepsi' || (b.guven || 'kesin') === g)
      && (onem.deger() === 'hepsi' || b.onem === onem.deger())
      && (!kural.value || b.kural === kural.value)
      && (!a || `${b.yer} ${b.baslik} ${b.kanit} ${b.standart} ${b.rol || ''}`.toLocaleLowerCase('tr').includes(a)));
    t.koy(l); sayac.textContent = son ? `${adet(l.length)} bulgu` : '';
    if (son && !l.length) t.bos(son.bulgular.length ? bosDurum('Bu süzgece uyan bulgu yok') : son.taranan ? bosDurum('Mühendislik bulgusu yok', `${adet(son.taranan)} dosya tarandı, seçili kurallarda sorun görülmedi.`) : bosDurum(dosyaYok, 'Klasör yolunu ve .gitignore ayarını kontrol et.'));
  }

  async function ayrinti(b) {
    gosterilen = b; kodP.hidden = !b;
    if (!b) { koy(sagUst, bosDurum('Bir bulgu seç', 'CPU/RAM/OS altı açıklama, Kötü vs İyi kod, Bağlamsal istisna notu ve kaynak kod burada açılır.')); return; }
    const kararTus = son?.klasor ? kucukTus('Bilinçli Karar -> .codeworkbench.json', async () => {
      const gerekce = await kararSor(b);
      if (!gerekce) return;
      try {
        await k.projeKararEkle({ klasor: son.klasor, kural: b.kural, yer: b.yer, satir: b.satir ?? null, gerekce });
        son.bulgular = son.bulgular.filter((x) => x !== b);
        son.karar_atlanan = (son.karar_atlanan || 0) + 1;
        seritCiz(); listele(); ayrinti(null);
        bildir('Karar .codeworkbench.json dosyasına kaydedildi — sonraki taramalarda hatırlanır.');
      } catch (e) { bildir(e.message, true); }
    }) : null;
    koy(sagUst, bulguAyrintisi(b, kararTus ? h('div', { className: 'etiketler' }, kararTus) : null));
    sagUst.scrollTop = 0;
    if (!b.satir) { kod.koy(b.kanit || 'Dosya bazlı genel bulgu.'); return; }
    try { const y = await k.cagir('goster', { klasor: son.klasor, dosya: b.yer, satir: b.satir }); if (gosterilen === b) kod.koy(y.metin, { ilkSatir: y.ilk, vurgu: b.satir }); } catch (e) { if (gosterilen === b) kod.koy(e.message); }
  }

  const seritCiz = () => koy(serit, onemSeridi(son?.bulgular ?? [], [
    ['Taranan dosya', son?.taranan ?? 0],
    ['Vendor atlanan', son?.atlanan_vendor ?? 0],
  ]));

  const tara = k.isTusu('Tara', async (belirtec) => {
    const secili = kutular.filter((x) => x.giris.checked).map((x) => x.bolum);
    if (!secili.length) throw Object.assign(Error('En az bir tarama bölümü seç.'), { kod: 'veri' });
    const yol = klasorYolu(klasor.value); k.yaz('klasor', yol); k.hedef(yol.split(/[\\/]/).pop());
    son = null; t.koy([]); ayrinti(null); seritCiz(); t.bos(bosDurum('Taranıyor', ''));
    const d = await k.cagir('tara', { klasor: yol, bolumler: secili, testler: testler.giris.checked, gitignore: gitignore.giris.checked }, { belirtec, ilerleme: ({ adim }) => { t.bos(bosDurum('Taranıyor', adim)); k.durum(adim); } });
    son = { ...d, klasor: yol };
    const m = new Map(); for (const b of d.bulgular) m.set(b.kural, { ad: b.baslik, alan: b.alan, n: (m.get(b.kural)?.n ?? 0) + 1 });
    koy(kural, h('option', { value: '' }, 'Bütün kurallar'), [...m].sort((a, b) => b[1].n - a[1].n).map(([id, x]) => h('option', { value: id, title: ALANLAR[x.alan]?.ad }, `${x.ad} (${x.n})`)));
    seritCiz(); listele();
    k.durum([
      `${ozeti(d)} · ${adet(d.taranan)} dosya · ${sure(d.sure)}`,
      d.atlanan_vendor && `${adet(d.atlanan_vendor)} vendor/minified atlandı`,
      d.karar_atlanan && `${adet(d.karar_atlanan)} kayıtlı karar uygulandı`,
      d.atlanan_test && `${adet(d.atlanan_test)} test atlandı`,
    ].filter(Boolean).join(' · '));
    k.kaydet({ hedef: yol, ozet: ozeti(d), sure: d.sure, bulgular: d.bulgular, toplam_satir: d.toplam_satir });
  }, { hata: (e) => { t.koy([]); t.bos(hataDurumu(e)); k.durum(e.message); } });

  seritCiz(); ayrinti(null);
  const sag = h('div', { className: 'dikey' }, pano('Mühendislik Ayrıntısı', {}, sagUst), bolucu('y', kodP, { ad: `${k.id}-alt`, ilk: 260, enAz: 90, enCok: 700, ters: true }), kodP);
  return {
    ust: [h('div', { className: 'uzar' }, k.alan('klasor', 'Klasör', klasor, { yan: true })), sec, tara],
    govde: h('div', {}, h('div', { className: 'pano' }, h('div', { className: 'pano-bas sarar', stil: { gap: '4px 18px', 'font-weight': 400, border: 0 } }, kutular, h('div', { className: 'dik' }), testler, gitignore)), serit,
      h('div', { className: 'yatay' }, pano([h('div', { className: 'bitisik' }, guven, k.bilgi('guven', 'Katman')), h('div', { className: 'bitisik' }, onem, k.bilgi('onem', 'Önem')), h('div', { className: 'bitisik' }, kural, k.bilgi('kural', 'Kural')), h('div', { className: 'bitisik' }, ara, k.bilgi('ara', 'Ara'), sayac)], { sarar: true }, t.el), bolucu('d', sag, { ad: `${k.id}-sag`, ilk: 450, enAz: 300, enCok: 820, ters: true }), sag)),
    acilinca: () => { if (!son) klasor.focus(); },
    gelen: (y) => { if (typeof y === 'string' && y) { klasor.value = y; tara.basla(); } },
  };
}
