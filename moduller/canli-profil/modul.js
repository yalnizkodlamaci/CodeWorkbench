import { adet, h, koy, sure } from '/cekirdek/oge.js';
import { bolucu, bosDurum, giris, hataDurumu, kucukTus, pano, secim, serit, tus } from '/cekirdek/bilesen.js';
import { onemEtiketi } from '/cekirdek/bulgular.js';
import { tablo } from '/cekirdek/tablo.js';

function grafikSvg(ornekler, seriler, birim) {
  const NS = 'http://www.w3.org/2000/svg', W = 440, H = 148, P = 14;
  const svg = document.createElementNS(NS, 'svg');
  svg.setAttribute('viewBox', `0 0 ${W} ${H}`); svg.setAttribute('class', 'cp-svg');
  const maxD = Math.max(1, ...seriler.flatMap((s) => ornekler.map(s.al))) * 1.12;
  for (let i = 1; i <= 3; i++) {
    const y = P + ((H - 2 * P) * i) / 4;
    const ln = document.createElementNS(NS, 'line');
    ln.setAttribute('x1', '0'); ln.setAttribute('x2', String(W)); ln.setAttribute('y1', String(y)); ln.setAttribute('y2', String(y));
    ln.setAttribute('stroke', 'rgba(255,255,255,0.06)'); ln.setAttribute('stroke-width', '1'); svg.append(ln);
  }
  if (ornekler.length >= 2) {
    for (const s of seriler) {
      const pts = ornekler.map((o, idx) => {
        const x = P + (idx / (ornekler.length - 1)) * (W - 2 * P);
        const y = H - P - (s.al(o) / maxD) * (H - 2 * P);
        return `${x.toFixed(1)},${y.toFixed(1)}`;
      }).join(' ');
      const pl = document.createElementNS(NS, 'polyline');
      pl.setAttribute('fill', 'none'); pl.setAttribute('stroke', s.renk); pl.setAttribute('stroke-width', '2'); pl.setAttribute('points', pts);
      svg.append(pl);
    }
  }
  const etiket = document.createElementNS(NS, 'text');
  etiket.setAttribute('x', '8'); etiket.setAttribute('y', '13'); etiket.setAttribute('fill', '#948fa8'); etiket.setAttribute('font-size', '10');
  etiket.textContent = `Üst: ${maxD.toFixed(1)} ${birim}`;
  svg.append(etiket);
  return svg;
}

export default {
  ad: 'Canlı RAM & CPU',
  simge: 'M3 12h4l3-7 4 14 3-7h4',
  sira: 20,
  stil: 'stil.css',
  bilgi: {
    ne: 'Bilgisayarda çalışan gerçek süreçlerin (Node, .NET, Python, Rust, masaüstü EXE) Özel RAM, Çalışma Seti, CPU %, Handle ve Thread metriklerini canlı izler; doğrusal regresyonla bellek sızıntısı ile sağlıklı GC testeresini ayırt eder.',
    alan: ['MEM', 'OBS'],
    sonuc: 'Kendi uygulamanı çalıştırıp buradan seçerek yük altında bellek sızıntısı, handle artışı ve GC temizleme davranışını anlık gör.',
  },
  alanlar: {
    ara: { ne: 'Süreç adı, PID veya çalışma zamanına göre süzer (ör. node, dotnet, python).' },
    aralik: { ne: 'Örnekleme sıklığı. 500 ms GC testeresini net gösterir.' },
    sure: { ne: 'İzlemenin otomatik duracağı süre. İstediğin an Durdur düğmesine basabilirsin.' },
  },
  ekran(k) {
    let secili = null, ornekler = [], sonAnaliz = null;
    const ara = giris({ placeholder: 'node, dotnet, python, exe...', value: k.al('ara', ''), stil: { width: '190px' }, oninput: () => yenile() });
    const aralik = secim([[250, '250 ms'], [500, '500 ms'], [1000, '1 sn']], k.al('aralik', 500), { stil: { width: '88px' }, onchange: () => k.yaz('aralik', Number(aralik.value)) });
    const sureSec = secim([[15, '15 sn'], [30, '30 sn'], [60, '1 dk'], [180, '3 dk']], k.al('sure', 30), { stil: { width: '78px' }, onchange: () => k.yaz('sure', Number(sureSec.value)) });

    const seritEl = h('div'), grafikEl = h('div', { className: 'cp-grafikler' }), bulguEl = h('div', { className: 'cp-bulgu-alan' });

    const t = tablo({
      ad: 'Çalışan süreçler',
      secince: (s) => { secili = s; if (s) k.durum(`Seçili süreç: ${s.ad} (PID ${s.pid}) · ${s.ozel_mb.toFixed(1)} MB`); },
      acinca: (s) => { secili = s; izleTus.basla(); },
      sutunlar: [
        { ad: 'PID', en: 66, sayi: true, mono: true, al: (s) => s.pid },
        { ad: 'Süreç', oran: 1.4, enAz: 130, al: (s) => s.ad },
        { ad: 'Ortam', en: 106, al: (s) => s.calisma_zamani },
        { ad: 'Özel RAM', en: 86, sayi: true, al: (s) => s.ozel_mb, ciz: (s) => `${s.ozel_mb.toFixed(1)} MB` },
        { ad: 'Handle', en: 68, sayi: true, al: (s) => s.handle },
        { ad: 'Thread', en: 58, sayi: true, al: (s) => s.thread },
      ],
    });

    async function yenile() {
      k.yaz('ara', ara.value.trim());
      try {
        const l = await k.cagir('surecler', ara.value.trim());
        t.koy(l);
        if (!l.length) t.bos(bosDurum('Eşleşen süreç bulunamadı', 'Süzgeci temizleyip Yenile düğmesine bas.'));
      } catch (e) { t.bos(hataDurumu(e)); }
    }

    function ciz() {
      const son = ornekler.at(-1);
      const tepe = ornekler.reduce((m, o) => Math.max(m, o.ozel_mb), 0);
      const egim = sonAnaliz ? `${sonAnaliz.ram_egim_mb_dk >= 0 ? '+' : ''}${sonAnaliz.ram_egim_mb_dk.toFixed(1)} MB/dk` : '-';
      koy(seritEl, serit([
        ['Özel RAM', son ? `${son.ozel_mb.toFixed(1)} MB` : '-', 'r-mor'],
        ['Tepe RAM', tepe ? `${tepe.toFixed(1)} MB` : '-'],
        ['CPU %', son ? `%${son.cpu.toFixed(1)}` : '-', 'r-mavi'],
        ['Handle', son ? son.handle : 0],
        ['Thread', son ? son.thread : 0],
        ['RAM Eğimi', egim, sonAnaliz?.ram_egim_mb_dk >= 12 ? 'r-kritik' : 'r-iyi'],
      ]));

      koy(grafikEl,
        h('div', { className: 'cp-kart' },
          h('div', { className: 'cp-kart-bas' }, h('b', {}, 'Bellek (Özel RAM & Çalışma Seti)'), h('span', {}, `${ornekler.length} örnek`)),
          grafikSvg(ornekler, [{ al: (o) => o.ozel_mb, renk: '#8b62ff' }, { al: (o) => o.calisma_mb, renk: '#38bdf8' }], 'MB'),
          h('div', { className: 'cp-lejant' }, h('span', {}, h('i', { stil: { background: '#8b62ff' } }), 'Özel RAM (Private)'), h('span', {}, h('i', { stil: { background: '#38bdf8' } }), 'Çalışma Seti (Working Set)')),
        ),
        h('div', { className: 'cp-kart' },
          h('div', { className: 'cp-kart-bas' }, h('b', {}, 'CPU % ve Handle Sayısı'), h('span', {}, son ? `${son.sn} sn` : '')),
          grafikSvg(ornekler, [{ al: (o) => o.cpu, renk: '#35c79f' }, { al: (o) => o.handle / 10, renk: '#f08f24' }], '% / H÷10'),
          h('div', { className: 'cp-lejant' }, h('span', {}, h('i', { stil: { background: '#35c79f' } }), 'CPU %'), h('span', {}, h('i', { stil: { background: '#f08f24' } }), 'Handle (÷10 ölçek)')),
        ),
      );

      if (!sonAnaliz) {
        koy(bulguEl, h('p', { className: 'soluk' }, ornekler.length ? 'Canlı veri akıyor... Durdurulduğunda veya süre dolduğunda GC/sızıntı teşhisi çıkar.' : 'Soldan bir süreç seçip İzle düğmesine bas (çift tıkla da başlar).'));
      } else {
        koy(bulguEl,
          h('div', { className: 'cp-bulgu-kart' },
            h('b', { className: 'parlak' }, `Teşhis: ${sonAnaliz.ozet}`),
            h('span', { className: 'soluk' }, `GC düşüş sayısı: ${sonAnaliz.gc_dusus} · Handle farkı: ${sonAnaliz.handle_artis >= 0 ? '+' : ''}${sonAnaliz.handle_artis} · Süre: ${sure(sonAnaliz.sure)}`),
          ),
          ...sonAnaliz.bulgular.map((b) => h('div', { className: 'cp-bulgu-kart' },
            h('div', { className: 'etiketler' }, onemEtiketi(b.onem), h('b', { className: 'parlak' }, b.baslik)),
            h('code', {}, b.kanit),
            h('p', { className: 'soluk' }, b.cozum),
          )),
        );
      }
    }

    const izleTus = k.isTusu('İzle', async (belirtec) => {
      if (!secili) throw Object.assign(Error('Önce soldaki listeden izlenecek süreci seç.'), { kod: 'veri' });
      ornekler = []; sonAnaliz = null; k.hedef(`${secili.ad} (${secili.pid})`); ciz();
      const d = await k.cagir('izle', { pid: secili.pid, ad: secili.ad, aralik_ms: Number(aralik.value), sure_sn: Number(sureSec.value) }, {
        belirtec,
        ilerleme: ({ ornek }) => { if (ornek) { ornekler.push(ornek); ciz(); k.durum(`${secili.ad}: ${ornek.ozel_mb.toFixed(1)} MB · CPU %${ornek.cpu.toFixed(1)} · ${ornek.handle} handle`); } },
      });
      sonAnaliz = d; ornekler = d.ornekler; ciz();
      k.durum(`${d.hedef} · ${d.ozet}`);
      k.kaydet({ hedef: d.hedef, ozet: d.ozet, sure: d.sure, bulgular: d.bulgular });
    });

    const yenileTus = tus('Yenile', yenile);
    ciz(); yenile();
    const solP = pano(['Çalışan süreçler', kucukTus('Yenile', yenile)], { esnek: false }, t.el);
    const sagP = pano('Canlı RAM, CPU & GC Teşhisi', {}, h('div', { className: 'kaydir' }, grafikEl, bulguEl));

    return {
      ust: [k.alan('ara', 'Süzgeç', ara, { yan: true }), k.alan('aralik', 'Aralık', aralik, { yan: true }), k.alan('sure', 'Süre', sureSec, { yan: true }), yenileTus, izleTus],
      govde: h('div', {}, seritEl, h('div', { className: 'yatay' }, solP, bolucu('d', solP, { ad: 'cp-sol', ilk: 470, enAz: 300, enCok: 760 }), sagP)),
      acilinca: () => yenile(),
    };
  },
};
