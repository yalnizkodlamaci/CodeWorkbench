import { adet, h, klasorYolu, koy, sure } from '/cekirdek/oge.js';
import { bilgiSatiri, bolucu, bosDurum, giris, hataDurumu, kucukTus, pano, parcali, sekmeler, serit, tus } from '/cekirdek/bilesen.js';
import { ALANLAR, ONEM, SUTUN, alanEtiketi, guvenEtiketi, oncelikli, onemEtiketi } from '/cekirdek/bulgular.js';
import { tablo } from '/cekirdek/tablo.js';

const REHBER = [
  { alan: 'MEM', kaynak: 'Microsoft .NET GC & V8 Heap Rehberi', maddeler: [
    { kod: 'MEM-01', ad: 'Stack vs Heap ve küçük değişmez değerler', ne: 'Kısa ömürlü küçük DTO/struct yapıları heap baskısı oluşturmamalı (C# readonly record struct, Span<T>, ArrayPool<T>).', elle: 'Sıcak döngülerde saniyede binlerce nesne ayırıyor musun? Canlı RAM & CPU ekranında testere davranışını doğrula.' },
    { kod: 'MEM-02', ad: 'GC Gen2 / LOH (>85 KB) ve sızıntı kontrolü', ne: 'Büyük tamponlar, sınırsız static/Map önbellekleri ve temizlenmeyen timer/dinleyiciler zamanla OOM yaratır.', elle: 'Uygulamayı 3 dakika yük altında çalıştırıp Canlı RAM & CPU ekranında eğimin 0\'a yakın kaldığını doğrula.' },
    { kod: 'MEM-03', ad: 'Deterministik kaynak kapatma (IDisposable / with / stream)', ne: 'Dosya, soket, DB bağlantısı ve HTTP istemcileri sızmamalı; büyük dosyalar akışla (stream) okunmalı.', elle: 'Handle sayısının yük sonrası başlangıç değerine döndüğünü doğrula.' },
  ]},
  { alan: 'ASY', kaynak: 'Microsoft Async & Node.js Event Loop Best Practices', maddeler: [
    { kod: 'ASY-01', ad: 'Deadlock ve Thread-Pool açlığı koruması', ne: 'C# .Result/.Wait() ve async void, Node.js senkron I/O event loop ve iş parçacıklarını dondurur.', elle: 'Yüksek eşzamanlılıkta thread sayısının kontrolsüz fırlamadığını doğrula.' },
    { kod: 'ASY-02', ad: 'Timeout, iptal (CancellationToken) ve paralellik', ne: 'Her dış çağrıda timeout/AbortSignal bulunmalı; bağımsız işlemler döngüde sıralı await yerine kontrollü paralel koşmalı.', elle: 'Bağımlı servis 10 sn yanıt vermediğinde uygulamanın kilitlenmeden zaman aşımı döndüğünü test et.' },
  ]},
  { alan: 'ALG', kaynak: 'Algoritmik Karmaşıklık & Veri Yapıları', maddeler: [
    { kod: 'ALG-01', ad: 'O(n²) / O(n³) gizli ve açık döngülerin giderilmesi', ne: 'İç içe döngüler ve döngü içi .includes/.find/.Contains aramaları veri büyüyünce sistemi kilitler.', elle: 'Büyük veri (10.000+ kayıt) ile arama/eşleştirme işlemlerinin 50 ms altında kaldığını ölç.' },
    { kod: 'ALG-02', ad: 'Sıcak yolda gereksiz Regex / Sort / Shift ayırmaları', ne: 'Regex nesneleri tek kez derlenmeli, kuyruk için O(1) veri yapısı seçilmeli.', elle: 'Tekrarlı işlemlerde CPU % kullanımının sabit kaldığını kontrol et.' },
  ]},
  { alan: 'STR', kaynak: 'SQLite WAL & İlişkisel Veritabanı Mühendisliği', maddeler: [
    { kod: 'STR-01', ad: 'JSON dosya yazma yerine atomik yazım veya SQLite WAL', ne: 'Doğrudan .json üzerine yazmak elektrik kesintisi/çökmede veriyi bozar; eşzamanlı trafikte veri kaybı yaratır.', elle: 'Sık yazılan uygulama verilerinin SQLite WAL (busy_timeout ile) veya yönetilen DB\'de tutulduğunu doğrula.' },
    { kod: 'STR-02', ad: 'N+1 sorgu, SELECT *, LIMIT ve Transaction disiplini', ne: 'Döngü içi sorgular ve limitsiz SELECT tablolar büyüyünce DB\'yi çökertir.', elle: 'Çoklu yazmaların tek transaction içinde ve sorguların indeksli/sayfalı olduğunu kontrol et.' },
  ]},
  { alan: 'CLD', kaynak: '12-Factor App & Azure Well-Architected Reliability', maddeler: [
    { kod: 'CLD-01', ad: 'Bulut kalıcılığı (geçici disk tuzağından kaçınma)', ne: 'Konteyner/serverless yerel diski her deploy\'da silinir; kalıcı dosya ve veri bulut depolamaya (R2/S3/DB) yazılmalıdır.', elle: 'Konteyner/sunucu yeniden başlatıldığında kullanıcı verilerinin ve yüklenen dosyaların korunduğunu doğrula.' },
    { kod: 'CLD-02', ad: 'Zarif kapanış (SIGTERM) ve ortam yapılandırması', ne: 'Uygulama kapanırken açık istekleri bitirip DB\'yi kapatmalı; sabit localhost yerine env değişkeni kullanmalıdır.', elle: 'Sunucuya SIGTERM gönderildiğinde veri bozulmadan temiz kapandığını doğrula.' },
  ]},
  { alan: 'API', kaynak: 'Google SRE Four Golden Signals', maddeler: [
    { kod: 'API-01', ad: 'Çoklu API yük altında p95/p99 gecikme ve 5xx dayanımı', ne: 'Aynı anda birden çok uç noktaya yüzlerce istek geldiğinde p99 makul kalmalı ve 5xx üretmemelidir.', elle: 'Çoklu API Yük Testi modülünde gerçekçi ağırlıklarla en az 500 istek koşup p99 ve RAM sıçramasını ölç.' },
    { kod: 'API-02', ad: 'Hız sınırlama (Rate Limit) ve geri basınç (Backpressure)', ne: 'Ani trafik patlamaları sistemi çökertmek yerine 429 veya kuyruk sınırı ile dengelenmelidir.', elle: 'Ağır uç noktalarda üst eşzamanlılık sınırının devrede olduğunu doğrula.' },
  ]},
  { alan: 'ARC', kaynak: 'Temiz Mimari & Bakım Yapılabilirlik', maddeler: [
    { kod: 'ARC-01', ad: 'Modülerlik, God File/Function ve dairesel bağımlılık kontrolü', ne: 'Aşırı büyük dosyalar, derin iç içelik ve dairesel importlar hata oranını ve değişiklik maliyetini artırır.', elle: 'Kritik iş kurallarının arayüz ve altyapıdan ayrıldığını doğrula.' },
    { kod: 'ARC-02', ad: 'Hata yönetimi ve sessiz catch bloklarının temizlenmesi', ne: 'Yutulan istisnalar arızaların kök nedenini gizler.', elle: 'Tüm hata yollarının anlamlı hata kodu ve bağlam kaydettiğini kontrol et.' },
  ]},
  { alan: 'OBS', kaynak: 'Google SRE Gözlemlenebilirlik', maddeler: [
    { kod: 'OBS-01', ad: 'Yapılandırılmış loglama ve /health + /ready uçları', ne: 'Ham konsol çıktıları yerine seviyeli/yapılandırılmış log ve sağlık uç noktaları bulunmalıdır.', elle: '/health ucunun 200 döndüğünü ve hata loglarının izlenebilir olduğunu doğrula.' },
  ]},
  { alan: 'PKG', kaynak: 'Paket & Derleme Optimizasyonu', maddeler: [
    { kod: 'PKG-01', ad: 'Lockfile, sabit sürümler ve paket şişkinliği temizliği', ne: 'Kilit dosyası tekrarlanabilir derleme sağlar; ağır/eski paketler ve büyük dosyalar açılışı yavaşlatır.', elle: 'Temiz bir ortamda kurulumun aynı sürümlerle hatasız derlendiğini doğrula.' },
  ]},
  { alan: 'TST', kaynak: 'Otomatik Kalite Kapısı & AI Doğrulama', maddeler: [
    { kod: 'TST-01', ad: 'Otomatik testler, linter ve CLI kalite kapısı', ne: 'Her değişiklik öncesi otomatik test ve Code Workbench CLI taraması regresyonu önler.', elle: 'AI & CLI Köprüsü ekranından git pre-commit kancasını veya AI doğrulama kuralını etkinleştir.' },
  ]},
];

const ADIM = { bekliyor: ['Sırada', 'bilgi'], suruyor: ['Çalışıyor', 'orta'], bitti: ['Bitti', 'gecti'], atlandi: ['Atlandı', 'bilgi'], hata: ['Hata', 'yuksek'] };

export default {
  ad: 'Mühendislik Haritası',
  simge: 'M3 6l6-2 6 2 6-2v14l-6 2-6-2-6 2V6zM9 4v14M15 6v14',
  sira: 2,
  stil: 'stil.css',
  bilgi: {
    ne: 'Microsoft Well-Architected, .NET GC, Node.js, SQLite WAL, 12-Factor ve Google SRE ilkelerini 10 mühendislik alanında toplar. "Tam Denetim" düğmesi tüm 5 statik kod/mimari/paket tarayıcısını tek seferde çalıştırır.',
    alan: ['MEM', 'ASY', 'ALG', 'STR', 'CLD', 'API', 'ARC', 'OBS', 'PKG', 'TST'],
    sonuc: 'Önce proje klasörünü seç ve "Tam Denetim"e bas; ardından her alanın açık bulgularını ve elle kontrol maddelerini buradan takip et.',
  },
  alanlar: {
    klasor: { ne: 'Tam denetimde tüm 5 mühendislik tarayıcısının birlikte denetleyeceği proje klasörü.' },
  },
  ekran(k) {
    let seciliAlan = REHBER[0], katalog = [], tani = {}, adimlar = [], seciliMadde = null;
    const klasor = giris({ placeholder: 'C:\\Projeler\\uygulamam', value: k.al('klasor', ''), onchange: () => klasorDegisti() });
    const sec = tus('Klasör seç', async () => { const y = await k.klasorSec(); if (y) { klasor.value = y; await klasorDegisti(); } });
    const yol = () => klasorYolu(klasor.value);

    const elleAnahtar = () => 'elle:' + (yol() || 'genel').toLowerCase();
    let cevap = {};
    const cevapOku = () => { cevap = k.al(elleAnahtar(), {}); };
    const isaretle = (kod, durum) => { if (durum) cevap[kod] = durum; else delete cevap[kod]; k.yaz(elleAnahtar(), cevap); ciz(false); };

    const solEl = h('div', { className: 'kaydir hm-listeler' }), seritEl = h('div'), taniBar = h('div', { className: 'hm-etiket-bar' });
    const aciklama = h('div', { className: 'hm-ne' }), sagEl = h('div', { className: 'kaydir kaplar' }), adimEl = h('div', { className: 'kaydir kaplar' });

    const maddeT = tablo({
      ad: 'Mühendislik maddeleri',
      secince: (m) => { seciliMadde = m; if (m) ayrintiCiz(m); },
      sutunlar: [
        { ad: 'Kod', en: 74, mono: true, al: (m) => m.kod },
        { ad: 'Mühendislik İlkesi', oran: 2, enAz: 180, al: (m) => m.ad, ciz: (m) => h('span', { className: 'parlak' }, m.ad) },
        { ad: 'Elle Kontrol', en: 96, al: (m) => cevap[m.kod] || '', ciz: (m) => {
          const d = cevap[m.kod];
          return h('span', { className: `onem ${d === 'gecti' ? 'gecti' : d === 'kaldi' ? 'kritik' : 'bilgi'}` }, d === 'gecti' ? 'Geçti' : d === 'kaldi' ? 'Kaldı' : d === 'yok' ? 'Uygun değil' : 'Bekliyor');
        }},
      ],
    });

    const kuralT = tablo({
      ad: 'Tüm kurallar',
      secince: (r) => r && kuralAyrinti(r),
      sutunlar: [SUTUN.guven, SUTUN.onem, SUTUN.puan, SUTUN.alan, { ad: 'Standart', en: 90, al: (r) => r.standart }, { ad: 'Kural', oran: 2, enAz: 170, al: (r) => r.baslik }, { ad: 'Modül', en: 135, al: (r) => k.kayit.modulAdi(r.modul) }],
    });

    const ara = giris({ placeholder: 'Kural ara...', stil: { width: '180px' }, oninput: () => kuralCiz() });
    const kuralCiz = () => {
      const a = ara.value.trim().toLocaleLowerCase('tr');
      kuralT.koy(katalog.filter((x) => !a || `${x.baslik} ${x.ad} ${x.alan} ${x.standart} ${k.kayit.modulAdi(x.modul)}`.toLocaleLowerCase('tr').includes(a)));
    };

    const maddeEl = h('div', { className: 'dikey' }, aciklama, maddeT.el);
    const kuralEl = h('div', { className: 'dikey' }, h('div', { className: 'suzgec-satiri' }, ara), kuralT.el);
    const denetimEl = h('div', { className: 'dikey' }, adimEl);
    const orta = sekmeler('Harita', [{ ad: 'Alan Maddeleri', el: maddeEl }, { ad: 'Tüm Kurallar', el: kuralEl }, { ad: 'Tam Denetim', el: denetimEl }]);

    function ayrintiCiz(m) {
      const ilgiliKurallar = katalog.filter((r) => r.alan === seciliAlan.alan);
      const aciklar = oncelikli(k.kayit.acik().filter((b) => b.alan === seciliAlan.alan));
      const d = cevap[m.kod] || '';
      koy(sagEl, h('div', { className: 'ayrinti' },
        h('div', { className: 'etiketler' }, alanEtiketi(seciliAlan.alan), h('span', { className: 'onem bilgi' }, m.kod)),
        h('h2', {}, m.ad),
        h('p', {}, m.ne),
        h('div', { className: 'hm-soru', 'data-durum': d },
          h('b', {}, 'Elle doğrulama kontrolü'),
          h('p', { className: 'soluk' }, m.elle),
          parcali(m.kod, [['', 'Bekliyor'], ['gecti', 'Geçti'], ['kaldi', 'Kaldı'], ['yok', 'Uygun değil']], d, (v) => { isaretle(m.kod, v); ayrintiCiz(m); }),
        ),
        aciklar.length > 0 && h('div', {},
          h('h3', {}, `Bu alandaki açık bulgular (${aciklar.length})`),
          aciklar.slice(0, 8).map((b) => h('div', { className: 'bilgi-satir' }, onemEtiketi(b.onem), h('span', {}, `${b.baslik} (${b.yer}${b.satir ? ':' + b.satir : ''})`))),
        ),
        h('div', {},
          h('h3', {}, `Otomatik denetleyen kurallar (${ilgiliKurallar.length})`),
          ilgiliKurallar.map((r) => h('div', { className: 'bilgi-satir' }, h('span', {}, r.baslik), h('span', { className: 'soluk' }, k.kayit.modulAdi(r.modul)))),
        ),
        bilgiSatiri('Kaynak rehber', seciliAlan.kaynak),
      ));
    }

    function kuralAyrinti(r) {
      koy(sagEl, h('div', { className: 'ayrinti' },
        h('div', { className: 'etiketler' }, guvenEtiketi(r.guven), onemEtiketi(r.onem), alanEtiketi(r.alan), h('span', { className: 'onem bilgi' }, r.standart)),
        h('h2', {}, r.baslik),
        r.en_baslik && h('div', { className: 'en-alt mono' }, r.en_baslik),
        r.donanim && h('div', { className: 'ogren-kutu' }, h('h3', {}, 'CPU / RAM / OS Altında Ne Oluyor?'), h('p', {}, r.donanim)),
        r.istisna_notu && h('div', { className: 'istisna-kutu' }, h('h3', {}, 'Bağlam & İstisna Notu'), h('p', {}, r.istisna_notu)),
        h('div', {}, h('h3', {}, 'Özet & Çözüm'), h('p', {}, `${r.anlam} ${r.cozum}`)),
        h('div', {}, bilgiSatiri('Kural kodu', r.ad), bilgiSatiri('Etki puanı', `${r.puan} / 10`), bilgiSatiri('Modül', k.kayit.modulAdi(r.modul)), kucukTus('Modülü aç', () => k.ac(r.modul, yol()))),
      ));
    }

    function adimCiz() {
      if (!adimlar.length) return koy(adimEl, bosDurum('Tek tuşla Tam Mühendislik Denetimi', 'Yukarıdan proje klasörünü seç ve Tam Denetim düğmesine bas. 5 statik tarayıcı sırayla çalışıp sonuçları Özet ve AI raporuna işler.'));
      koy(adimEl, adimlar.map((a) => h('div', { className: 'hm-adim' },
        h('span', { className: 'onem ' + ADIM[a.hal][1] }, ADIM[a.hal][0]),
        h('div', {}, h('b', {}, a.ad), h('small', {}, a.ileti || 'Bekliyor')),
        a.hal === 'bitti' && kucukTus('Aç', () => k.ac(a.id)),
      )));
    }

    async function klasorDegisti() {
      const y = yol(); klasor.value = y; k.yaz('klasor', y); k.hedef(y.split(/[\\/]/).pop()); cevapOku(); tani = {};
      if (y) try { tani = await k.cagir('tani', y); } catch {}
      ciz();
    }

    const tam = k.isTusu('Tam Denetim', async (belirtec) => {
      const y = yol();
      if (!y) { klasor.focus(); throw Object.assign(Error('Önce taranacak proje klasörünü seç.'), { kod: 'veri' }); }
      if (!Object.keys(tani).length) await klasorDegisti();
      const isler = k.tamDenetimler().filter((x) => x.girdi === 'klasor');
      orta.sec(2); const bas = Date.now(); let bitti = 0, sorun = 0;
      adimlar = isler.map((x) => ({ ...x, hal: 'bekliyor', ileti: '' })); adimCiz();
      for (const a of adimlar) {
        if (belirtec.aborted) { a.hal = 'atlandi'; a.ileti = 'Durduruldu'; continue; }
        a.hal = 'suruyor'; adimCiz(); k.durum(`${a.ad} taranıyor...`);
        try {
          const s = await a.calistir({ klasor: y }, { belirtec, ilerleme: ({ adim }) => { a.ileti = adim; adimCiz(); } });
          a.hal = 'bitti'; a.ileti = `${s.ozet} · ${s.bakilan} · ${sure(s.sure)}`; bitti++;
        } catch (e) { a.hal = e.kod === 'iptal' ? 'atlandi' : 'hata'; a.ileti = e.message; if (a.hal === 'hata') sorun++; }
        adimCiz();
      }
      ciz();
      k.durum(`Tam denetim bitti: ${bitti} modül · ${adet(k.kayit.acik().length)} açık bulgu · ${sure(Date.now() - bas)}`);
    }, { hata: (e) => { k.durum(e.message); if (!adimlar.length) koy(adimEl, hataDurumu(e)); } });

    function ciz(yenile = true) {
      const acik = k.kayit.acik();
      const toplamMadde = REHBER.reduce((n, g) => n + g.maddeler.length, 0);
      const isaretli = Object.values(cevap).filter(Boolean).length;
      koy(seritEl, serit([
        ['Mühendislik Alanı', REHBER.length],
        ['Otomatik Kural', katalog.length, 'r-mor'],
        ['Kontrol Maddesi', toplamMadde],
        ['Elle İşaretlenen', `${isaretli} / ${toplamMadde}`],
        ['Açık Bulgu', acik.length, acik.length ? 'r-yuksek' : 'r-iyi'],
      ]));
      const izler = Object.entries(tani).map(([ad, n]) => h('span', { className: 'kod' }, `${ad.toUpperCase()} (${n})`));
      koy(taniBar, izler.length ? ['Tespit edilen yığın: ', ...izler] : 'Proje klasörü seçildiğinde teknoloji yığını otomatik tanınır.');

      koy(solEl, REHBER.map((g) => {
        const bulguSay = acik.filter((b) => b.alan === g.alan).length;
        const kuralSay = katalog.filter((r) => r.alan === g.alan).length;
        return h('button', { type: 'button', className: 'hm-liste', 'aria-pressed': g === seciliAlan, onclick: () => { seciliAlan = g; seciliMadde = null; ciz(); orta.sec(0); } },
          h('span', {}, h('b', {}, `${g.alan} · ${ALANLAR[g.alan].ad}`), h('small', {}, g.kaynak)),
          h('span', { className: 'hm-sayi' }, bulguSay > 0 && h('i', {}, bulguSay), `${kuralSay} kural`),
        );
      }));

      koy(aciklama, h('b', {}, `${seciliAlan.alan} · ${ALANLAR[seciliAlan.alan].ad}`), h('span', {}, `${ALANLAR[seciliAlan.alan].ne} (${seciliAlan.kaynak})`));
      maddeT.koy(seciliAlan.maddeler);
      orta.say(0, seciliAlan.maddeler.length); orta.say(1, katalog.length || '');
      if (yenile) { if (seciliMadde && seciliAlan.maddeler.includes(seciliMadde)) ayrintiCiz(seciliMadde); else koy(sagEl, bosDurum('Bir madde veya kural seç', 'Ayrıntılı açıklama, otomatik kurallar ve elle kontrol seçenekleri burada açılır.')); }
    }

    cevapOku(); adimCiz(); ciz();
    k.kayit.dinle(() => ciz(false));
    k.kurallar().then((l) => { katalog = l; kuralCiz(); ciz(false); });
    if (yol()) klasorDegisti();

    const solP = pano('10 Mühendislik Alanı', { esnek: false }, solEl);
    const sagP = pano('Ayrıntı & Doğrulama', {}, sagEl);
    return {
      ust: [h('div', { className: 'uzar' }, k.alan('klasor', 'Proje klasörü', klasor, { yan: true })), sec, tam],
      govde: h('div', {}, seritEl, h('div', { className: 'pano' }, taniBar),
        h('div', { className: 'yatay' }, solP, bolucu('d', solP, { ad: 'hm-sol', ilk: 268, enAz: 200, enCok: 420 }), pano(orta, {}, maddeEl, kuralEl, denetimEl), bolucu('d', sagP, { ad: 'hm-sag', ilk: 380, enAz: 280, enCok: 680, ters: true }), sagP)),
      acilinca: () => ciz(false),
    };
  },
};
