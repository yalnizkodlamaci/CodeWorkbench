import { adet, h, klasorYolu, koy } from '/cekirdek/oge.js';
import { bildir, bosDurum, giris, kapatmaSimgesi, kopyala, kucukTus, pano, serit, tus } from '/cekirdek/bilesen.js';
import { metinKutusu } from '/cekirdek/metin.js';

export default {
  ad: 'Kod DNA\'m',
  simge: 'M8 3c0 5 8 5 8 9s-8 4-8 9M16 3c0 5-8 5-8 9s8 4 8 9M8 7h8M9 12h6M8 17h8',
  sira: 28,
  stil: 'stil.css',
  bilgi: {
    ne: 'Kendi referans projelerinden (en çok 4) kişisel mimari & okunabilirlik DNA\'nı çıkarır; eski projendeki mühendislik anti-pattern\'lerini ise karantinaya alır ki AI stilini kopyalarken hatalarını klonlamasın.',
    alan: ['ARC', 'TST'],
    sonuc: 'Token şişirmeyen (~400 token) kompakt STYLE-DNA.md / AGENTS.md dosyasını üretip tek tıkla kopyalayabilir veya yeni projene yazabilirsin.',
  },
  alanlar: {
    klasor: { ne: 'Kendi yazım tarzını örnekleyen referans proje klasörü.' },
    hedef: { ne: 'STYLE-DNA.md veya AGENTS.md dosyasının kaydedileceği yeni proje klasörü.' },
  },
  ekran(k) {
    let klasorler = k.al('klasorler', []);
    if (!Array.isArray(klasorler)) klasorler = [];
    let son = null;

    const girdi = giris({ placeholder: 'C:\\Projeler\\uygulamam', onkeydown: (e) => { if (e.key === 'Enter') ekle(); } });
    const hedefIn = giris({ placeholder: 'Yeni proje klasörü (STYLE-DNA.md yazmak için)', value: k.al('hedef', '') });
    const listeEl = h('div', { className: 'dna-chip-list' });
    const oneriEl = h('div', { className: 'dna-oneriler' });
    const seritEl = h('div');
    const stilEl = h('div', { className: 'dna-kolon kaydir' });
    const karantinaEl = h('div', { className: 'dna-kolon kaydir' });
    const mdKutu = metinKutusu('STYLE-DNA.md / AGENTS.md');

    function listeCiz() {
      k.yaz('klasorler', klasorler);
      koy(listeEl, klasorler.length
        ? klasorler.map((y, i) => h('span', { className: 'dna-chip' },
            h('span', { title: y }, y.split(/[\\/]/).pop() || y),
            h('button', { type: 'button', className: 'simgeli', title: 'Çıkar', onclick: () => { klasorler.splice(i, 1); listeCiz(); } }, kapatmaSimgesi())))
        : h('span', { className: 'soluk' }, 'Henüz referans proje eklenmedi — aşağıdan hazır projelerine tek tıkla basabilir veya Klasör seç kullanabilirsin.'));
    }

    function ekleYol(y) {
      const temiz = klasorYolu(y);
      if (!temiz) return;
      if (!klasorler.includes(temiz)) {
        klasorler = [...klasorler, temiz].slice(0, 4);
        listeCiz();
      }
    }

    function ekle() {
      ekleYol(girdi.value);
      girdi.value = '';
    }

    const secTus = tus('Klasör ekle', async () => {
      const y = await k.klasorSec();
      if (y) ekleYol(y);
    });

    const analizTus = k.isTusu('DNA Çıkar', async () => {
      if (girdi.value.trim()) ekle();
      if (!klasorler.length) throw Object.assign(Error('Önce en az 1 referans proje klasörü ekle.'), { kod: 'veri' });
      const d = await k.cagir('analiz', { klasorler });
      son = d;
      koy(seritEl, serit([
        ['Referans Proje', d.projeler.join(', '), 'r-mor'],
        ['Taranan Dosya', adet(d.taranan_dosya)],
        ['Toplam Satır', adet(d.toplam_satir)],
        ['Karantina Anti-Pattern', d.karantina.length, d.karantina.length ? 'r-yuksek' : 'r-iyi'],
        ['AGENTS.md Boyutu', `~${adet(d.tahmini_token)} token`, 'r-mavi'],
      ]));

      koy(stilEl,
        h('div', { className: 'dna-kart iyi' },
          h('h3', {}, '1. Mimari & Katman Haritası (AI Bunu Klonlayacak)'),
          h('p', { className: 'parlak' }, d.mimari_tarz),
          d.katmanlar.length ? h('div', { className: 'dna-etiketler' }, d.katmanlar.map((x) => h('span', { className: 'kod' }, x))) : null,
          d.dosya_son_ekleri.length ? h('p', { className: 'soluk' }, `Dosya rol son ekleri: ${d.dosya_son_ekleri.join(' · ')}`) : null,
          h('p', { className: 'soluk' }, `Ortalama dosya boyutu: ~${d.ort_dosya_satiri} satır · Yorum oranı: %${d.yorum_orani_yuzde} · Türkçe tanımlayıcı: %${d.tr_tanimlayici_orani_yuzde}`),
        ),
        h('div', { className: 'dna-kart' },
          h('h3', {}, '2. Dil Kalıpları & İsimlendirme DNA\'n'),
          h('ul', { className: 'dna-ul' },
            ...d.dil_kaliplari.map((x) => h('li', {}, x)),
            ...d.isimlendirme.map((x) => h('li', {}, x)),
          ),
        ),
        d.kutuphaneler.length ? h('div', { className: 'dna-kart' },
          h('h3', {}, '3. Tercih Ettiğin Kütüphaneler'),
          h('div', { className: 'dna-etiketler' }, d.kutuphaneler.map((x) => h('span', { className: 'onem bilgi' }, x))),
        ) : null,
      );

      koy(karantinaEl,
        h('div', { className: 'dna-kart uyari' },
          h('h3', {}, '🚫 Anti-Pattern Karantinası (Yankı Odası Koruması)'),
          h('p', { className: 'soluk' }, 'Referans projende bulunan mühendislik hataları AI\'nın stiline ALINMAZ; tam tersine "bunu ASLA klonlama" listesine yazılır ve sana kişisel gelişim notu olarak gösterilir.'),
        ),
        d.karantina.length
          ? d.karantina.map((q) => h('div', { className: 'dna-karantina-satir' },
              h('div', { className: 'etiketler' }, h('span', { className: 'onem yuksek' }, `${q.adet}×`), h('b', { className: 'parlak' }, q.baslik)),
              h('code', {}, `${q.kural} · örn. ${q.ornek_yer}`),
              h('p', { className: 'soluk' }, q.neden_klonlanmaz),
            ))
          : h('div', { className: 'dna-kart iyi' }, h('p', {}, 'Referans projende yüksek güvenli anti-pattern bulunmadı — tertemiz DNA!')),
      );

      mdKutu.koy(d.agents_md);
      kopyalaTus.disabled = false;
      kaydetStyleTus.disabled = false;
      kaydetAgentsTus.disabled = false;
      k.durum(`Kod DNA çıkarıldı: ${d.projeler.join(', ')} (~${d.tahmini_token} token, ${d.karantina.length} karantina)`);
    });

    const kopyalaTus = kucukTus('STYLE-DNA.md Kopyala', () => son && kopyala(son.agents_md, 'Kod DNA (STYLE-DNA.md)'), { disabled: true });
    const hedefSecTus = kucukTus('Hedef seç', async () => { const y = await k.klasorSec(); if (y) { hedefIn.value = y; k.yaz('hedef', y); } });

    async function dosyayaYaz(ad) {
      if (!son) return;
      const y = klasorYolu(hedefIn.value) || klasorler[0];
      if (!y) return bildir('Önce hedef proje klasörü seç.', true);
      k.yaz('hedef', y);
      try {
        const r = await k.cagir('yaz', { klasor: y, dosya_adi: ad, icerik: son.agents_md });
        bildir(`Kaydedildi: ${r.yol}`);
      } catch (e) { bildir(e.message, true); }
    }
    const kaydetStyleTus = kucukTus('Projeye STYLE-DNA.md Yaz', () => dosyayaYaz('STYLE-DNA.md'), { disabled: true });
    const kaydetAgentsTus = kucukTus('AGENTS.md Yaz', () => dosyayaYaz('AGENTS.md'), { disabled: true });

    // Bilgisayarda bulunan projeleri hızlı öneri olarak listele
    k.cagir('oneri_klasorler').then((l) => {
      if (!Array.isArray(l) || !l.length) return;
      koy(oneriEl, h('span', { className: 'soluk' }, 'Hızlı ekle:'), ...l.map((y) => {
        const ad = y.split(/[\\/]/).pop() || y;
        return kucukTus(`+ ${ad}`, () => { ekleYol(y); analizTus.basla(); });
      }));
      if (!klasorler.length) {
        ekleYol(l[0]);
      }
    }).catch(() => {});

    listeCiz();
    koy(seritEl, serit([
      ['Amaç', 'AI senin tarzında okunaklı yazsın'],
      ['Q2 Koruması', 'Eski hatalar karantinaya alınır'],
      ['Token Bütçesi', '~350–450 token (sıfır şişme)'],
    ]));
    koy(stilEl, bosDurum('Referans projeni seç ve "DNA Çıkar" de', 'Kendi beğendiğin 1–4 projeyi ekleyince mimari, isimlendirme ve dil DNA\'n çıkarılır.'));
    koy(karantinaEl, bosDurum('Anti-Pattern Karantinası', 'Referans projede tespit edilen mühendislik hataları AI\'dan izole edilip burada listelenir.'));
    mdKutu.koy('DNA çıkarıldığında AI ajanlarına vereceğin kompakt Teknik İngilizce STYLE-DNA.md burada oluşur.');

    return {
      ust: [h('div', { className: 'uzar' }, k.alan('klasor', 'Referans proje', girdi, { yan: true })), secTus, analizTus],
      govde: h('div', {},
        h('div', { className: 'pano dna-ust' }, listeEl, oneriEl),
        seritEl,
        h('div', { className: 'yatay dna-orta' },
          pano('Okunabilirlik & Mimari DNA\'n', {}, stilEl),
          pano('Karantina (Klonlanmayacak Alışkanlıklar)', {}, karantinaEl),
          pano(['AI İçin STYLE-DNA.md', kopyalaTus], { sag: [hedefSecTus, kaydetStyleTus, kaydetAgentsTus] },
            h('div', { className: 'dna-hedef' }, hedefIn), mdKutu.el),
        ),
      ),
    };
  },
};
