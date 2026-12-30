import { adet, h, koy, sure } from '/cekirdek/oge.js';
import { bolucu, bosDurum, giris, hataDurumu, kapatmaSimgesi, kucukTus, pano, secim, serit, tus } from '/cekirdek/bilesen.js';
import { onemEtiketi } from '/cekirdek/bulgular.js';
import { tablo } from '/cekirdek/tablo.js';

const VARSAYILAN_UCLAR = [
  { ad: 'Sağlık ucu', yontem: 'GET', url: 'http://localhost:3000/health', govde: '', agirlik: 1 },
  { ad: 'Liste API', yontem: 'GET', url: 'http://localhost:3000/api/items', govde: '', agirlik: 2 },
];

export default {
  ad: 'Çoklu API Yük Testi',
  simge: 'M4 17l6-6 4 4 6-8M16 7h4v4',
  sira: 21,
  stil: 'stil.css',
  bilgi: {
    ne: 'Birden çok API uç noktasına aynı anda kontrollü yük gönderir; RPS, p50/p95/p99 gecikme, 5xx/429 hata dağılımını ve istersen hedef sunucu sürecinin yük altındaki canlı RAM sıçramasını ölçer.',
    alan: ['API', 'MEM'],
    sonuc: '"Birden fazla API\'ye yüzlerce istek atılsaydı ne olurdu?" sorusunu kendi makinen üzerinde saniyeler içinde ölçer.',
  },
  alanlar: {
    toplam: { ne: 'Tüm uç noktalara ağırlıklarına göre dağıtılacak toplam istek sayısı (1–10.000).' },
    es: { ne: 'Aynı anda çalışan eşzamanlı işçi (kullanıcı) sayısı (1–200).' },
    zaman: { ne: 'Her tekil istek için milisaniye cinsinden zaman aşımı.' },
    pid: { ne: 'İsteğe bağlı: Yük altındayken RAM artışı izlenecek yerel sunucu sürecinin PID numarası.' },
  },
  ekran(k) {
    let hedefler = k.al('hedefler', VARSAYILAN_UCLAR);
    if (!Array.isArray(hedefler) || !hedefler.length) hedefler = structuredClone(VARSAYILAN_UCLAR);
    let son = null;
    let referans = k.al('referans', null);

    const toplamIn = giris({ value: String(k.al('toplam', 200)), stil: { width: '74px' } });
    const esIn = giris({ value: String(k.al('es', 20)), stil: { width: '58px' } });
    const zamanIn = giris({ value: String(k.al('zaman', 8000)), stil: { width: '72px' } });
    const pidSec = secim([['', 'PID izleme kapalı']], '', { stil: { width: '160px' } });

    const listeEl = h('div', { className: 'ys-liste' }), seritEl = h('div'), kiyasEl = h('div'), ramEl = h('div'), bulguEl = h('div', { className: 'ys-bulgular' });

    function kiyasCiz() {
      if (!son || !referans) { koy(kiyasEl); return; }
      const pct = (yeni, eski) => eski > 0 ? Math.round(((yeni - eski) / eski) * 100) : 0;
      const rpsFark = pct(son.rps, referans.rps);
      const p99Fark = pct(son.p99_ms, referans.p99_ms);
      koy(kiyasEl, h('div', { className: 'ys-kiyas-kutu' },
        h('b', {}, 'Önce vs Sonra Kanıtı'),
        h('span', { className: rpsFark >= 0 ? 'r-iyi' : 'r-kritik' }, `RPS: ${referans.rps} -> ${son.rps} (${rpsFark >= 0 ? '+' : ''}${rpsFark}%)`),
        h('span', { className: p99Fark <= 0 ? 'r-iyi' : 'r-kritik' }, `p99: ${referans.p99_ms}ms -> ${son.p99_ms}ms (${p99Fark >= 0 ? '+' : ''}${p99Fark}%)`),
        h('span', { className: son.hata_orani <= referans.hata_orani ? 'r-iyi' : 'r-kritik' }, `Hata: %${referans.hata_orani} -> %${son.hata_orani}`),
        kucukTus('Referansı temizle', () => { referans = null; k.yaz('referans', null); kiyasCiz(); }),
      ));
    }

    const referansTus = tus('Referans (Önce) Kaydet', () => {
      if (!son) return;
      referans = { rps: son.rps, p50_ms: son.p50_ms, p95_ms: son.p95_ms, p99_ms: son.p99_ms, hata_orani: son.hata_orani };
      k.yaz('referans', referans);
      kiyasCiz();
      k.durum(`Referans kaydedildi (${son.rps} RPS, p99 ${son.p99_ms} ms) — kodu düzeltip yeniden test et.`);
    }, { disabled: true });

    const t = tablo({
      ad: 'Uç nokta sonuçları',
      bos: bosDurum('Çoklu API yük testine hazır', 'Soldan bir veya birden çok API uç noktası tanımla ve Başlat düğmesine bas.'),
      sutunlar: [
        { ad: 'Yöntem', en: 62, mono: true, al: (u) => u.yontem },
        { ad: 'Uç nokta', oran: 1.8, enAz: 160, al: (u) => u.url },
        { ad: 'İstek', en: 58, sayi: true, al: (u) => u.istek },
        { ad: 'RPS', en: 64, sayi: true, al: (u) => u.rps },
        { ad: 'p50', en: 64, sayi: true, al: (u) => u.p50_ms, ciz: (u) => `${u.p50_ms} ms` },
        { ad: 'p95', en: 64, sayi: true, al: (u) => u.p95_ms, ciz: (u) => `${u.p95_ms} ms` },
        { ad: 'p99', en: 68, sayi: true, al: (u) => u.p99_ms, ciz: (u) => h('span', { className: u.p99_ms > 500 ? 'r-kritik' : 'r-iyi' }, `${u.p99_ms} ms`) },
        { ad: '2xx', en: 54, sayi: true, al: (u) => u.kod_2xx },
        { ad: '429', en: 48, sayi: true, al: (u) => u.kod_429 },
        { ad: '5xx/Hata', en: 74, sayi: true, al: (u) => u.hata, ciz: (u) => h('span', { className: u.hata ? 'r-kritik' : 'soluk' }, u.hata) },
      ],
    });

    function hedefleriCiz() {
      k.yaz('hedefler', hedefler);
      koy(listeEl, hedefler.map((u, idx) => {
        const y = secim(['GET', 'POST', 'PUT', 'PATCH', 'DELETE', 'HEAD'], u.yontem, { onchange: () => { u.yontem = y.value; k.yaz('hedefler', hedefler); } });
        const url = giris({ value: u.url, placeholder: 'http://localhost:3000/api/...', oninput: () => { u.url = url.value; k.yaz('hedefler', hedefler); } });
        const ag = giris({ value: String(u.agirlik ?? 1), title: 'Trafik ağırlığı', oninput: () => { u.agirlik = Math.max(1, Number(ag.value) || 1); k.yaz('hedefler', hedefler); } });
        const govde = giris({ value: u.govde ?? '', placeholder: 'İsteğe bağlı JSON gövde (POST/PUT)', oninput: () => { u.govde = govde.value; k.yaz('hedefler', hedefler); } });
        const ad = giris({ value: u.ad ?? '', placeholder: 'Etiket (ör. Sipariş oluştur)', oninput: () => { u.ad = ad.value; k.yaz('hedefler', hedefler); } });
        return h('div', { className: 'ys-kart' },
          h('div', { className: 'ys-satir' }, y, url, ag,
            h('button', { type: 'button', className: 'simgeli', title: 'Kaldır', onclick: () => { if (hedefler.length > 1) { hedefler.splice(idx, 1); hedefleriCiz(); } } }, kapatmaSimgesi()),
          ),
          h('div', { className: 'ys-alt-satir' }, ad, govde),
        );
      }));
    }

    async function surecleriYukle() {
      try {
        const l = await k.cagir('surecler');
        const onceki = pidSec.value;
        koy(pidSec, h('option', { value: '' }, 'Sunucu RAM izleme kapalı'),
          l.slice(0, 45).map((s) => h('option', { value: String(s.pid) }, `${s.ad} (${s.pid}) · ${s.ozel_mb.toFixed(0)} MB`)));
        pidSec.value = onceki;
      } catch {}
    }

    function seritCiz(ara = null) {
      if (ara) {
        koy(seritEl, serit([
          ['İlerleme', `${adet(ara.tamamlanan)} / ${adet(ara.toplam)}`, 'r-mor'],
          ['Anlık RPS', ara.rps, 'r-mavi'],
          ['Hata', ara.hata, ara.hata ? 'r-kritik' : 'r-iyi'],
          ['Sunucu RAM', ara.ram_mb != null ? `${ara.ram_mb.toFixed(1)} MB` : '-'],
        ]));
        return;
      }
      koy(seritEl, serit([
        ['Toplam İstek', son?.toplam_istek ?? 0],
        ['RPS', son ? son.rps : '-', 'r-mavi'],
        ['p50', son ? `${son.p50_ms} ms` : '-'],
        ['p95', son ? `${son.p95_ms} ms` : '-'],
        ['p99', son ? `${son.p99_ms} ms` : '-', son?.p99_ms > 500 ? 'r-kritik' : 'r-iyi'],
        ['Hata Oranı', son ? `%${son.hata_orani}` : '-', son?.hata_orani > 1 ? 'r-kritik' : 'r-iyi'],
      ]));
    }

    const baslat = k.isTusu('Başlat', async (belirtec) => {
      const gecerli = hedefler.filter((u) => u.url.trim());
      if (!gecerli.length) throw Object.assign(Error('En az bir geçerli API adresi yaz.'), { kod: 'veri' });
      const toplam_istek = Math.max(1, Number(toplamIn.value) || 200);
      const eszamanli = Math.max(1, Number(esIn.value) || 16);
      const zaman_asimi_ms = Math.max(500, Number(zamanIn.value) || 8000);
      const pid = pidSec.value ? Number(pidSec.value) : null;
      k.yaz('toplam', toplam_istek); k.yaz('es', eszamanli); k.yaz('zaman', zaman_asimi_ms);
      son = null; t.koy([]); koy(ramEl); koy(bulguEl); t.bos(bosDurum('Yük testi çalışıyor...', `${gecerli.length} uç noktaya ${adet(toplam_istek)} istek gönderiliyor`));

      const d = await k.cagir('calistir', {
        hedefler: gecerli.map((u) => ({ ad: u.ad || '', yontem: u.yontem || 'GET', url: u.url.trim(), basliklar: [], govde: u.govde || '', agirlik: Number(u.agirlik) || 1 })),
        toplam_istek, eszamanli, zaman_asimi_ms, pid,
      }, {
        belirtec,
        ilerleme: (ara) => { seritCiz(ara); k.durum(`${ara.tamamlanan}/${ara.toplam} · ${ara.rps} RPS · ${ara.hata} hata`); },
      });

      son = d; referansTus.disabled = false; seritCiz(); kiyasCiz(); t.koy(d.uclar); k.hedef(`${d.uclar.length} API · ${d.rps} RPS`);
      if (d.pid_ram) {
        const fark = d.pid_ram.tepe - d.pid_ram.bas;
        koy(ramEl, h('div', { className: 'ys-ram-kutu' },
          h('b', {}, `Sunucu RAM Davranışı (PID ${pid})`),
          h('span', {}, `Başlangıç: ${d.pid_ram.bas.toFixed(1)} MB · Tepe: ${d.pid_ram.tepe.toFixed(1)} MB · Son: ${d.pid_ram.son.toFixed(1)} MB (${fark >= 0 ? '+' : ''}${fark.toFixed(1)} MB)`),
        ));
      }
      koy(bulguEl, d.bulgular.length
        ? d.bulgular.map((b) => h('div', { className: 'ys-bulgu' },
            h('div', { className: 'etiketler' }, onemEtiketi(b.onem), h('b', { className: 'parlak' }, b.baslik)),
            h('code', {}, b.kanit), h('p', { className: 'soluk' }, b.cozum)))
        : h('p', { className: 'soluk' }, 'Yük testi sırasında darboğaz veya 5xx hatası görülmedi. (Dijkstra Notu: Küçük yerel veriyle temiz geçmek, büyük üretim verisinde ve günlerce açık kalmada sorun olmayacağını tek başına kanıtlamaz — Statik Radar + Canlı Profil ile birlikte doğrula.)'));
      k.durum(`${d.ozet} · ${sure(d.sure)}`);
      k.kaydet({ hedef: d.hedef, ozet: d.ozet, sure: d.sure, bulgular: d.bulgular });
    }, { hata: (e) => { t.bos(hataDurumu(e)); k.durum(e.message); } });

    hedefleriCiz(); seritCiz(); surecleriYukle();
    const solP = pano(['API Uç Noktaları', kucukTus('+ Uç ekle', () => { hedefler.push({ ad: '', yontem: 'GET', url: 'http://localhost:3000/', govde: '', agirlik: 1 }); hedefleriCiz(); })], { esnek: false }, h('div', { className: 'kaydir' }, listeEl));
    const sagAlt = pano('Yük Bulguları & Önce/Sonra', { esnek: false }, h('div', { className: 'kaydir' }, kiyasEl, ramEl, bulguEl));
    const sag = h('div', { className: 'dikey' }, pano('Uç Nokta Performans Tablosu', {}, t.el), bolucu('y', sagAlt, { ad: 'ys-alt', ilk: 210, enAz: 90, enCok: 500, ters: true }), sagAlt);

    return {
      ust: [
        k.alan('toplam', 'İstek', toplamIn, { yan: true }),
        k.alan('es', 'Eşzamanlı', esIn, { yan: true }),
        k.alan('zaman', 'Timeout ms', zamanIn, { yan: true }),
        k.alan('pid', 'Sunucu', pidSec, { yan: true }),
        tus('Süreçler', surecleriYukle),
        referansTus,
        baslat,
      ],
      govde: h('div', {}, seritEl, h('div', { className: 'yatay' }, solP, bolucu('d', solP, { ad: 'ys-sol', ilk: 440, enAz: 300, enCok: 720 }), sag)),
    };
  },
};
