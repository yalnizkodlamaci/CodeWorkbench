import { h, klasorYolu, koy } from '/cekirdek/oge.js';
import { bildir, bosDurum, giris, kapatmaSimgesi, kopyala, kucukTus, pano, secim, sekmeler, serit, tus } from '/cekirdek/bilesen.js';
import { metinKutusu } from '/cekirdek/metin.js';

export default {
  ad: 'AI, MCP & CLI',
  simge: 'M4 5h16v14H4zM8 9l3 3-3 3M13 15h4',
  sira: 30,
  stil: 'stil.css',
  bilgi: {
    ne: 'Code Workbench\'i Antigravity, Claude Code ve Cursor ajanlarına yerel MCP sunucusu (`CodeWorkbench.exe mcp`) veya CLI (`--ai-dossier`) olarak bağlar; Teknik İngilizce AI İnceleme Dosyası, Mimari Röntgen ve `.codeworkbench.json` proje karar hafızasını yönetir.',
    alan: ['OBS', 'TST'],
    sonuc: 'AI ajanına MCP veya CLI ile bağlandığında ajan kendi başına Röntgen + AI İnceleme Dosyası çeker, kodun niyetini okuyup yanlış alarmları eler ve yalnızca gerçek sorunları düzeltir.',
  },
  alanlar: {
    klasor: { ne: 'AI İnceleme Dosyası, Mimari Röntgen, Git kancası veya karar hafızası incelenecek proje klasörü.' },
    enAz: { ne: 'Hangi önem ve üzerindeki bulguların dahil edileceği.' },
  },
  ekran(k) {
    let exe = 'CodeWorkbench.exe', kancaHal = { git: false, kurulu: false };
    const klasor = giris({ placeholder: 'C:\\Projeler\\uygulamam', value: k.al('klasor', ''), onchange: () => guncelle() });
    const sec = tus('Klasör seç', async () => { const y = await k.klasorSec(); if (y) { klasor.value = y; guncelle(); } });
    const enAz = secim([['0', 'Kritik'], ['1', 'Yüksek'], ['2', 'Orta'], ['3', 'Düşük']], String(k.al('enAz', '2')), { stil: { width: '92px' }, onchange: () => { k.yaz('enAz', enAz.value); guncelle(); } });
    const enAzAd = () => ['kritik', 'yuksek', 'orta', 'dusuk'][Number(enAz.value)] ?? 'orta';

    const seritEl = h('div');
    const komutPre = h('pre', { className: 'ai-kod' }), mcpPre = h('pre', { className: 'ai-kod' }), kuralPre = h('pre', { className: 'ai-kod' });
    const kancaBilgi = h('span', { className: 'soluk' });
    const dossierKutu = metinKutusu('AI İnceleme Dosyası (EN)');
    const xrayKutu = metinKutusu('Mimari Röntgen (X-Ray)');
    const cliKutu = metinKutusu('CLI Çıktısı');
    const kararEl = h('div', { className: 'kaydir ai-karar-liste' });

    const cliKomut = () => {
      const y = klasorYolu(klasor.value) || 'C:\\Projeler\\uygulamam';
      return `"${exe}" tara "${y}" --en-az ${enAzAd()} --ai-dossier code-workbench-dossier.md --json code-workbench.json`;
    };

    const mcpConfig = () => JSON.stringify({
      mcpServers: {
        'code-workbench': {
          command: exe,
          args: ['mcp'],
        },
      },
    }, null, 2);

    const aiKuralMetni = () => {
      const y = klasorYolu(klasor.value) || '.';
      return `## Code Workbench v2 — Contextual Engineering Protocol (AGENTS.md / CLAUDE.md)
When auditing or finishing a feature in this repo:
1. Run MCP tool \`codeworkbench_scan_dossier(path="${y}")\` (or CLI: \`"${exe}" tara "${y}" --en-az ${enAzAd()} --ai-dossier code-workbench-dossier.md\`).
2. Read the Architectural X-Ray AND every Tier 1 / Tier 2 finding.
3. **Contextual Verification Protocol (DO NOT blindly obey warnings!):**
   - Inspect surrounding code to understand real intent, data bounds (\`n\`), and process lifecycle.
   - Classify each finding as \`REAL_BUG\` (fix cleanly), \`DISMISSED_INTENTIONAL\` (cite exact code lines proving bound/lifecycle — vague guesses like "probably small" are FORBIDDEN!), or \`TRADEOFF_ASK_USER\`.
   - Record proven intentional decisions via \`codeworkbench_record_decision\` so \`.codeworkbench.json\` remembers them.
4. Re-run Code Workbench to verify confirmed bugs are resolved.`;
    };

    async function kararlariYukle() {
      const y = klasorYolu(klasor.value);
      if (!y) { koy(kararEl, bosDurum('Proje klasörü seç', 'Bu projenin .codeworkbench.json geri bildirim hafızası burada görünür.')); return; }
      try {
        const b = await k.projeKararlar(y);
        const l = b?.kararlar ?? [];
        if (!l.length) {
          koy(kararEl, bosDurum('Kayıtlı proje kararı yok', 'Herhangi bir tarama ekranında bulguyu "Bilinçli Karar -> .codeworkbench.json" ile veya AI MCP aracıyla kaydettiğinde burada birikir.'));
          return;
        }
        koy(kararEl, l.map((x, idx) => h('div', { className: 'ai-karar-satir' },
          h('div', { className: 'ai-karar-ust' },
            h('span', { className: 'kod' }, x.kural),
            h('code', {}, `${x.yer}${x.satir ? ':' + x.satir : ''}`),
            h('span', { className: 'soluk' }, x.zaman || ''),
            h('button', { type: 'button', className: 'simgeli', title: 'Kararı sil', onclick: async () => { await k.projeKararSil(y, idx); bildir('Karar silindi.'); kararlariYukle(); } }, kapatmaSimgesi()),
          ),
          h('p', {}, x.gerekce),
        )));
      } catch (e) {
        koy(kararEl, bosDurum('Okunamadı', e.message));
      }
    }

    async function guncelle() {
      const y = klasorYolu(klasor.value);
      k.yaz('klasor', y);
      komutPre.textContent = cliKomut();
      mcpPre.textContent = mcpConfig();
      kuralPre.textContent = aiKuralMetni();
      kancaHal = { git: false, kurulu: false };
      if (y) {
        try { kancaHal = await k.cagir('kanca_durum', y); } catch {}
      }
      kancaBilgi.textContent = !y ? 'Klasör seçilmedi' : !kancaHal.git ? '.git deposu yok' : kancaHal.kurulu ? 'Pre-commit KURULU' : 'Pre-commit hazır';
      kancaKurTus.disabled = !kancaHal.git;
      kancaSilTus.hidden = !kancaHal.kurulu;
      kararlariYukle();
    }

    const kancaKurTus = kucukTus('Pre-commit kur', async () => {
      const y = klasorYolu(klasor.value);
      try { await k.cagir('kanca_kur', { klasor: y, exe, en_az: enAzAd() }); bildir('Git pre-commit kalite kapısı kuruldu.'); guncelle(); } catch (e) { bildir(e.message, true); }
    });
    const kancaSilTus = kucukTus('Kaldır', async () => {
      const y = klasorYolu(klasor.value);
      try { await k.cagir('kanca_kaldir', y); bildir('Pre-commit kancası kaldırıldı.'); guncelle(); } catch (e) { bildir(e.message, true); }
    }, { hidden: true });

    const onizleTus = k.isTusu('AI İnceleme Dosyası Üret', async () => {
      const y = klasorYolu(klasor.value);
      if (!y) throw Object.assign(Error('Önce bir proje klasörü seç.'), { kod: 'veri' });
      const d = await k.cagir('onizle', { klasor: y, en_az: Number(enAz.value) });
      dossierKutu.koy(d.prompt);
      xrayKutu.koy(d.xray_md);
      cliKutu.koy(d.cikti);
      koy(seritEl, serit([
        ['Sağlık Puanı', `${d.puan} / 100`, d.puan >= 85 ? 'r-iyi' : d.puan >= 60 ? 'r-orta' : 'r-kritik'],
        ['Kesin Hata', d.kesin, d.kesin ? 'r-kritik' : 'r-iyi'],
        ['İnceleme Radarı', d.inceleme, d.inceleme ? 'r-orta' : 'r-iyi'],
        ['Kod Boyutu', `${d.kloc} KLOC`, 'r-mavi'],
        ['Vendor Atlanan', d.atlanan_vendor],
      ]));
      k.durum(`AI İnceleme Dosyası hazır: Sağlık ${d.puan}/100 · ${d.kesin} kesin · ${d.inceleme} radar`);
    });

    const sekme = sekmeler('Çıktı', [
      { ad: 'AI İnceleme Dosyası (EN)', el: dossierKutu.el },
      { ad: 'Mimari Röntgen (X-Ray)', el: xrayKutu.el },
      { ad: 'Terminal Çıktısı', el: cliKutu.el },
      { ad: 'Karar Hafızası (.codeworkbench.json)', el: kararEl },
    ]);
    koy(seritEl, serit([['MCP Sunucusu', 'CodeWorkbench.exe mcp (5 araç)'], ['AI Protokolü', 'Bağlamsal Doğrulama + Mimari Röntgen'], ['Karar Hafızası', '.codeworkbench.json']]));
    dossierKutu.koy('Yukarıdan bir proje klasörü seçip "AI İnceleme Dosyası Üret" düğmesine bas.');
    xrayKutu.koy('Projenin sıcak dosyaları, DB/Disk/Ağ/Timer sınırları ve rol dağılımı burada görünür.');
    cliKutu.koy('Terminal özet çıktısı burada görünür.');

    k.exeYolu().then((y) => { exe = y; guncelle(); }).catch(() => guncelle());

    const ustKartlar = h('div', { className: 'ai-grid3' },
      h('div', { className: 'ai-kart' },
        h('h3', {}, '1. Yerel MCP Sunucusu (Antigravity / Claude / Cursor)'),
        mcpPre,
        h('div', { className: 'ai-satir' },
          kucukTus('MCP JSON Kopyala', () => kopyala(mcpConfig(), 'MCP yapılandırması')),
          h('span', { className: 'soluk' }, '5 araç: scan_dossier, xray, inspect_code, record_decision, extract_style_dna'),
        ),
      ),
      h('div', { className: 'ai-kart' },
        h('h3', {}, '2. AI Doğrulama Kuralı (AGENTS.md / CLAUDE.md)'),
        kuralPre,
        h('div', { className: 'ai-satir' },
          kucukTus('AI Kuralını Kopyala', () => kopyala(aiKuralMetni(), 'AI doğrulama kuralı')),
          kucukTus('AI İnceleme Dosyasını Kopyala', () => kopyala(dossierKutu.metin(), 'AI İnceleme Dosyası (EN)')),
        ),
      ),
      h('div', { className: 'ai-kart' },
        h('h3', {}, '3. Komut Satırı & Git Kalite Kapısı'),
        komutPre,
        h('div', { className: 'ai-satir' },
          kucukTus('CLI Kopyala', () => kopyala(cliKomut(), 'CLI komutu')),
          kancaKurTus, kancaSilTus, kancaBilgi,
        ),
      ),
    );

    return {
      ust: [h('div', { className: 'uzar' }, k.alan('klasor', 'Proje klasörü', klasor, { yan: true })), sec, k.alan('enAz', 'En az önem', enAz, { yan: true }), onizleTus],
      govde: h('div', {}, seritEl, h('div', { className: 'pano', stil: { flex: 'none' } }, ustKartlar), pano(sekme, {}, dossierKutu.el, xrayKutu.el, cliKutu.el, kararEl)),
    };
  },
};
