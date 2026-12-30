import { adet, h, koy, saat, sure, tarihSaat } from '/cekirdek/oge.js';
import { bilgiSatiri, bolucu, bosDurum, giris, kapatmaSimgesi, kopyala, kucukTus, pano, parcali, secim, sekmeler, sor, tus } from '/cekirdek/bilesen.js';
import { ALANLAR, ONEM, SUTUN, bulguAyrintisi, oncelikli, onemSeridi, saglikPuani, say } from '/cekirdek/bulgular.js';
import { tablo } from '/cekirdek/tablo.js';
import { aiPrompt, dosyaAdi, html, json, markdown, sarif } from './rapor.js';

const ONEMLI = ['kritik', 'yuksek', 'orta', 'dusuk'];
const HAL = { acik: ['Açık', 'gecti'], uyari: ['4xx Uyarı', 'orta'], sorun: ['5xx Hata', 'yuksek'], kapali: ['Kapalı', 'kritik'], bekliyor: ['Onay bekliyor', 'bilgi'] };

function yoksaySor(b) {
  return new Promise((r) => {
    const neden = giris({ placeholder: 'Somut kod kanıtı yaz (ör. Sabit 16x16x16 döngü / ömürlük heartbeat)' });
    const k = h('dialog', { 'aria-label': 'Bulguyu yoksay' },
      h('form', { method: 'dialog' },
        h('h2', {}, 'Bulguyu yoksay'),
        h('p', {}, `${b.baslik}\n${b.yer}${b.satir ? ':' + b.satir : ''}`),
        h('div', { className: 'alan' }, h('label', { className: 'alan-ust' }, 'Neden yoksayıyorsun?'), neden),
        h('div', { className: 'son' }, tus('Vazgeç', () => k.close('')), h('button', { className: 'tus ana', value: 'evet' }, 'Yoksay')),
      ));
    k.addEventListener('close', () => { r(k.returnValue === 'evet' ? (neden.value.trim() || 'Bilinçli karar') : null); k.remove(); });
    document.body.append(k); k.showModal(); neden.focus();
  });
}

export default {
  ad: 'Özet',
  simge: 'M4 4h7v9H4zM14 4h6v5h-6zM14 12h6v8h-6zM4 16h7v4H4z',
  sira: 1,
  stil: 'stil.css',
  bilgi: {
    ne: 'Bütün modüllerden gelen açık bulguları iki katmanlı güven (Kesin Hata vs İnceleme Radarı) ve KLOC-normalizeli Sağlık Puanı ile toplar; Teknik İngilizce AI İnceleme Dosyası üretir ve yerel API sağlığını izler.',
    alan: ['MEM', 'ASY', 'ALG', 'STR', 'CLD', 'API', 'ARC', 'OBS', 'PKG', 'TST'],
    sonuc: 'Üstteki "AI İnceleme Dosyası (EN)" düğmesiyle AI ajanına hem Mimari kanıtları hem Anti-Sycophancy çürütme kriterlerini tek tıkla verebilirsin.',
  },
  alanlar: {
    rapor: { ne: 'Açık bulguları HTML, Markdown, JSON veya SARIF olarak kaydeder ya da Teknik İngilizce AI İnceleme Dosyasını panoya kopyalar.' },
    dagilim: { ne: '10 yazılım mühendisliği alanına göre açık bulgu dağılımı. Bir satıra tıklayınca tablo o alana süzülür.' },
    saglik: { ne: 'Çalışan uygulamanın sağlık ucu (ör. http://localhost:3000/health).' },
    aralik: { ne: 'Uygulama açıkken sağlık adreslerinin otomatik kontrol aralığı.' },
  },
  ekran(k) {
    let seciliAlan = null, acik = [], gizliler = false;
    const seritEl = h('div'), dagilim = h('div', { className: 'dagilim' }), suzgec = h('span', { className: 'soluk' });
    const ayrinti = h('div', { className: 'kaydir kaplar' });
    const ayrintiBos = () => koy(ayrinti, bosDurum('Bir bulgu seç', 'CPU/RAM/OS altı açıklama, Kötü vs İyi kod, istisna notu ve kayıt geçmişi burada açılır.'));
    const guvenSuzgec = parcali('Katman', [['hepsi', 'Tümü'], ['kesin', 'Kesin'], ['inceleme', 'Radar']], 'hepsi', () => bulguCiz());

    const toplamSatirBul = () => {
      const n = k.kayit.hepsi().map((x) => x.toplam_satir || 0).filter((x) => x > 0);
      return n.length ? Math.max(...n) : 2500;
    };

    const t = tablo({
      ad: 'Açık bulgular',
      secince: (b) => {
        if (!b) return ayrintiBos();
        koy(ayrinti, bulguAyrintisi(b,
          h('div', {},
            bilgiSatiri('Modül', k.kayit.modulAdi(b.modul)),
            bilgiSatiri('Hedef', b.hedef),
            bilgiSatiri('Denetim zamanı', tarihSaat(b.zaman)),
            b.ilk < b.zaman && bilgiSatiri('İlk görülme', tarihSaat(b.ilk)),
            b.yoksay && bilgiSatiri('Yoksayma nedeni', b.yoksay.neden),
          ),
          h('div', { className: 'yan-yana' },
            b.yoksay
              ? kucukTus('Yoksaymayı geri al', () => { k.kayit.yoksay(b.iz); k.durum('Bulgu yeniden açıldı'); })
              : kucukTus('Yoksay', async () => { const neden = await yoksaySor(b); if (neden) { k.kayit.yoksay(b.iz, neden); k.durum('Bulgu yoksayıldı'); } }),
            kucukTus('Tek bulgu AI inceleme promptu (EN)', () => kopyala(aiPrompt({ bulgular: [b], hedef: b.hedef, toplamSatir: toplamSatirBul() }), 'Tek bulgu AI inceleme promptu')),
          ),
        ));
        ayrinti.scrollTop = 0; alt.sec(1);
      },
      sutunlar: [SUTUN.guven, SUTUN.onem, SUTUN.puan, SUTUN.alan, SUTUN.baslik, SUTUN.yer, { ad: 'Modül', en: 135, al: (b) => k.kayit.modulAdi(b.modul) }],
    });

    const kayitT = tablo({
      ad: 'Denetim kaydı',
      bos: bosDurum('Kayıt boş', 'Mühendislik Haritası -> Tam denetim ya da herhangi bir tarayıcıyı çalıştırdığında sonuçlar burada birikir.'),
      sutunlar: [
        { ad: 'Zaman', en: 132, al: (x) => x.zaman, ciz: (x) => tarihSaat(x.zaman) },
        { ad: 'Modül', en: 140, al: (x) => k.kayit.modulAdi(x.modul) },
        { ad: 'Hedef', oran: 1.2, enAz: 140, al: (x) => x.hedef },
        { ad: 'Sonuç', oran: 1.2, enAz: 140, al: (x) => x.ozet },
        { ad: 'Bulgu', en: 88, sayi: true, al: (x) => x.bulgular?.length, ciz: (x) => x.bulgular ? h('span', {}, adet(x.bulgular.length), x.yeni > 0 && h('span', { className: 'r-orta' }, ` +${adet(x.yeni)}`), x.duzelen > 0 && h('span', { className: 'r-iyi' }, ` −${adet(x.duzelen)}`)) : '' },
        { ad: 'Süre', en: 74, sayi: true, al: (x) => x.sure, ciz: (x) => x.sure ? sure(x.sure) : '' },
      ],
    });

    function bulguCiz() {
      acik = oncelikli(k.kayit.acik());
      const son = k.kayit.hepsi().at(-1), puan = saglikPuani(acik, toplamSatirBul());
      const puanSinif = puan >= 85 ? 'r-iyi' : puan >= 60 ? 'r-orta' : 'r-kritik';
      koy(seritEl, onemSeridi(acik, [
        ['Sağlık Puanı', `${puan} / 100`, puanSinif],
        ['Denetim', k.kayit.hepsi().length],
        ['Son denetim', son ? tarihSaat(son.zaman).slice(0, -3) : '-'],
      ]));

      const en = Math.max(1, ...Object.keys(ALANLAR).map((o) => acik.filter((b) => b.alan === o && b.onem !== 'bilgi').length));
      koy(dagilim, Object.entries(ALANLAR).map(([o, x]) => {
        const s = say(acik.filter((b) => b.alan === o)), n = ONEMLI.reduce((a, y) => a + s[y], 0);
        return h('button', { type: 'button', 'aria-pressed': seciliAlan === o, title: `${o} · ${x.ad}`, onclick: () => { seciliAlan = seciliAlan === o ? null : o; bulguCiz(); } },
          h('b', {}, o), h('span', {}, x.ad),
          h('div', { className: 'cubuk' }, ONEMLI.map((y) => s[y] > 0 && h('i', { className: y, stil: { width: `${s[y] / en * 100}%` } }))),
          h('span', { className: n ? 'n' : 'n sifir' }, adet(n)));
      }));

      const gizli = k.kayit.yoksayilan();
      if (!gizli.length) gizliler = false;
      gizliTus.hidden = !gizli.length;
      gizliTus.textContent = gizliler ? 'Açık bulgulara dön' : `Yoksayılanlar (${adet(gizli.length)})`;

      const kaynak = gizliler ? oncelikli(gizli) : acik;
      const g = guvenSuzgec.deger();
      const l = kaynak.filter((b) => (!seciliAlan || b.alan === seciliAlan) && (g === 'hepsi' || (b.guven || 'kesin') === g));
      t.koy(l);
      koy(suzgec, seciliAlan ? [`${seciliAlan} ${ALANLAR[seciliAlan].ad}, ${adet(l.length)} bulgu `, kucukTus('Süzgeci kaldır', () => { seciliAlan = null; bulguCiz(); })] : `${adet(l.length)} bulgu`);
      t.bos(k.kayit.hepsi().length
        ? bosDurum(seciliAlan || g !== 'hepsi' ? 'Bu süzgece uyan açık bulgu yok' : 'Açık bulgu yok — kod temiz!')
        : bosDurum('Henüz denetim yapılmadı', 'Sol menüden "Mühendislik Haritası" ekranına geçip proje klasörünü seçerek tek tuşla Tam Denetim başlatabilirsin.'));
      kayitT.koy([...k.kayit.hepsi()].reverse());
      alt.say(0, k.kayit.hepsi().length);
      for (const b of raporlar) b.disabled = !k.kayit.hepsi().length;
      aiTus.disabled = !acik.length;
    }

    const yazdir = (uzanti, uret) => async () => {
      const y = await k.dosyaYaz(dosyaAdi(uzanti), uret({ bulgular: acik, kayitlar: k.kayit.hepsi(), modulAdi: k.kayit.modulAdi, toplamSatir: toplamSatirBul() })).catch((e) => { k.durum(e.message); });
      if (y) k.durum(`Rapor kaydedildi: ${y}`);
    };
    const aiTus = tus('AI İnceleme Dosyası (EN)', () => kopyala(aiPrompt({ bulgular: acik, hedef: acik[0]?.hedef ?? 'Proje', toplamSatir: toplamSatirBul() }), 'AI İnceleme Dosyası (EN)'), { className: 'ana' });
    const raporlar = [tus('HTML', yazdir('html', html)), tus('Markdown', yazdir('md', markdown)), tus('JSON', yazdir('json', json)), tus('SARIF', yazdir('sarif', sarif))];
    const gizliTus = kucukTus('', () => { gizliler = !gizliler; ayrintiBos(); bulguCiz(); }, { hidden: true });
    const sil = kucukTus('Kaydı sil', async () => { if (await sor({ baslik: 'Bütün denetim kaydı silinsin mi?', metin: `${adet(k.kayit.hepsi().length)} denetim ve açık bulgular temizlenir.`, evet: 'Sil' })) { await k.kayit.sil(); k.durum('Kayıt silindi'); } });

    const kayitEl = h('div', { className: 'dikey' }, kayitT.el), ayrintiEl = h('div', { className: 'dikey' }, ayrinti);
    const alt = sekmeler('Alt bölme', [{ ad: 'Denetim kaydı', el: kayitEl }, { ad: 'Bulgu ayrıntısı & Donanım', el: ayrintiEl }], (n) => { sil.hidden = n !== 0; });

    /* ---------- Sağlık İzleme ---------- */
    const adresler = k.al('adresler', []), haller = new Map(), saglikEl = h('div', { className: 'kaydir' });
    const yeni = giris({ placeholder: 'http://localhost:3000/health', onkeydown: (e) => { if (e.key === 'Enter') ekle(); } });
    const aralik = secim([[0, 'Kapalı'], [15, '15 sn'], [60, '1 dk'], [300, '5 dk']], k.al('aralik', 0), { onchange: () => { k.yaz('aralik', Number(aralik.value)); kur(); } });

    async function bak(a, { sorma = false } = {}) {
      let x;
      try { x = await k.cagir('saglik', a, { sorma }); } catch (e) { x = e.kod === 'izin' || e.kod === 'iptal' ? { hal: 'bekliyor', ileti: 'Dış adres, onay bekliyor.' } : { hal: 'kapali', ileti: e.message }; }
      haller.set(a, { ...x, zaman: Date.now() }); saglikCiz();
    }
    function saglikCiz() {
      koy(saglikEl, adresler.length ? adresler.map((a) => {
        const x = haller.get(a), [ad, sinif] = x ? HAL[x.hal] : ['Bekliyor', 'bilgi'];
        return h('div', { className: 'saglik-satir', title: x?.ileti ?? null },
          h('span', { className: 'onem ' + sinif }, ad),
          h('span', { className: 'adres' }, a.replace(/^https?:\/\//, '')),
          h('span', { className: 'soluk' }, x?.durum ? `${x.durum} · ${sure(x.sure)}` : ''),
          h('span', { className: 'soluk' }, x ? saat(x.zaman) : ''),
          h('button', { type: 'button', className: 'simgeli', title: 'Çıkar', onclick: () => { adresler.splice(adresler.indexOf(a), 1); k.yaz('adresler', adresler); saglikCiz(); } }, kapatmaSimgesi()));
      }) : h('div', { className: 'kaplar', stil: { height: '100%' } }, bosDurum('İzlenen API ucu yok', 'Yerel sunucunun /health adresini ekleyebilirsin.')));
    }
    async function ekle() {
      const a = yeni.value.trim(); if (!a) return yeni.focus();
      const tam = a.includes('://') ? a : 'http://' + a;
      if (!URL.canParse(tam)) return k.durum('Adres okunamadı.');
      if (!adresler.includes(tam)) { adresler.push(tam); k.yaz('adresler', adresler); }
      yeni.value = ''; saglikCiz(); await bak(tam);
    }
    const simdi = kucukTus('Yokla', async () => { for (const a of [...adresler]) await bak(a); });
    let sayac; const kur = () => { clearInterval(sayac); const n = Number(aralik.value); if (n) sayac = setInterval(() => { for (const a of adresler) bak(a, { sorma: true }); }, n * 1000); };
    saglikCiz(); kur();

    k.kayit.dinle(bulguCiz); ayrintiBos(); bulguCiz();
    const lejant = h('div', { className: 'lejant' }, ONEMLI.map((o) => h('span', {}, h('i', { className: o }), ONEM[o][0])));
    const altP = pano(alt, { esnek: false, sag: [sil] }, kayitEl, ayrintiEl);
    const saglikP = pano(['API Sağlık İzleme'], { sag: simdi }, h('div', { className: 'saglik-ust' }, k.alan('saglik', 'Adres', h('div', { className: 'yan-yana' }, yeni, kucukTus('Ekle', ekle))), k.alan('aralik', 'Aralık', aralik)), saglikEl);
    const sag = h('div', { className: 'dikey' }, pano(['Mühendislik Alan Dağılımı', k.bilgi('dagilim', 'Dağılım')], { esnek: false }, dagilim, lejant), h('div', { stil: { height: '3px' } }), saglikP);

    return {
      ust: [h('div', { className: 'bosluk' }), aiTus, h('div', { className: 'dik' }), h('span', { className: 'soluk' }, 'Dışa aktar'), k.bilgi('rapor', 'Rapor'), raporlar],
      govde: h('div', {}, seritEl, h('div', { className: 'yatay' },
        h('div', { className: 'dikey' }, pano(['Açık mühendislik bulguları', guvenSuzgec, suzgec], { sag: [gizliTus, kucukTus('Tam denetime git', () => k.ac('harita'))] }, t.el), bolucu('y', altP, { ad: 'ozet-alt', ilk: 290, enAz: 90, enCok: 640, ters: true }), altP),
        bolucu('d', sag, { ad: 'ozet-sag', ilk: 400, enAz: 300, enCok: 620, ters: true }),
        sag)),
    };
  },
};
