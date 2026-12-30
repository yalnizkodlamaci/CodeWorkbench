// Rapor üreticileri: Teknik İngilizce AI İnceleme Dosyası, HTML, Markdown, JSON, SARIF.
import { tarihSaat } from '/cekirdek/oge.js';
import { ONEM, saglikPuani } from '/cekirdek/bulgular.js';

const kacir = (s) => String(s ?? '').replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' }[c]));
export const dosyaAdi = (uzanti) => `CodeWorkbench-Rapor-${new Date().toISOString().slice(0, 16).replace(/[:T]/g, '-')}.${uzanti}`;

export function aiPrompt({ bulgular, hedef = 'Selected project', toplamSatir = 2500 }) {
  const puan = saglikPuani(bulgular, toplamSatir);
  const kesin = bulgular.filter((b) => (b.guven || 'kesin') === 'kesin');
  const radar = bulgular.filter((b) => b.guven === 'inceleme');

  const satirlar = [
    '# Code Workbench v2 — Contextual Engineering Investigation Dossier',
    '',
    `- **Project:** \`${hedef}\``,
    `- **KLOC-Normalized Health Score:** **${puan}/100** | **High-Confidence (` + '`KESİN`' + `):** **${kesin.length}** | **Contextual Radar (` + '`İNCELEME`' + `):** **${radar.length}**`,
    `- **Date:** ${tarihSaat(Date.now())}`,
    '',
    '## 1. Contextual Verification Protocol (READ BEFORE EDITING)',
    '1. **Understand Intent First:** Read surrounding code to determine domain purpose, data size (`n`), and process lifecycle.',
    '2. **Anti-Sycophancy:** DO NOT blindly refactor bounded loops (`16x16x16` voxel/grid/matrix), process-lifetime singletons, or sequential stream/WebSocket loops.',
    '3. **Anti-Laziness (Strict Proof Rule):** You are FORBIDDEN from dismissing any item with vague guesses (*"probably small"*). To mark `DISMISSED_INTENTIONAL`, cite exact lines proving a bound, eviction, or lifecycle constraint. Otherwise ask the user (`TRADEOFF_ASK_USER`).',
    '4. **Verdicts:** Classify every item as `REAL_BUG` (fix cleanly), `DISMISSED_INTENTIONAL` (record in `.codeworkbench.json`), or `TRADEOFF_ASK_USER`.',
    '',
    `## 2. Tier 1 — High-Confidence Issues (${kesin.length})`,
    '',
  ];

  kesin.slice(0, 45).forEach((b, i) => {
    const yer = b.satir ? `${b.yer}:${b.satir}` : b.yer;
    satirlar.push(
      `### 1.${i + 1}. [${(b.onem || '').toUpperCase()}] ${b.en_baslik || b.baslik} — \`${yer}\` (role=\`${b.rol || 'cekirdek'}\`)`,
      `- **Rule / Pillar:** \`${b.kural}\` · ${b.alan} (${b.standart || 'Engineering'}) · Impact ${b.puan}/10`,
      b.kanit ? `- **Evidence:** \`${b.kanit.split('\n')[0].replace(/`/g, "'")}\`` : '',
      b.disprove_en ? `- **DISPROVE_CRITERIA:** ${b.disprove_en}` : '',
      '',
    );
  });

  satirlar.push(`## 3. Tier 2 — Contextual Radar Suspects (${radar.length} — Verify Intent First)`, '');
  const gruplar = new Map();
  for (const b of radar) {
    if (!gruplar.has(b.kural)) gruplar.set(b.kural, []);
    gruplar.get(b.kural).push(b);
  }
  for (const [kural, liste] of gruplar) {
    const ilk = liste[0];
    satirlar.push(
      `### \`${kural}\` — ${ilk.en_baslik || ilk.baslik} (${liste.length} hits)`,
      ilk.disprove_en ? `- **DISPROVE_CRITERIA:** ${ilk.disprove_en}` : '',
      ...liste.slice(0, 10).map((b) => `  - \`${b.satir ? `${b.yer}:${b.satir}` : b.yer}\` (role=\`${b.rol || 'cekirdek'}\`): \`${(b.kanit || '').split('\n')[0].replace(/`/g, "'").slice(0, 110)}\``),
      liste.length > 10 ? `  - _...and ${liste.length - 10} more occurrences_` : '',
      '',
    );
  }

  return satirlar.filter((x) => x !== null).join('\n');
}

export function markdown({ bulgular, kayitlar, modulAdi, toplamSatir = 2500 }) {
  const puan = saglikPuani(bulgular, toplamSatir);
  const s = [
    '# Code Workbench v2 — Yazılım Mühendisliği Raporu',
    '',
    `Oluşturulma: ${tarihSaat(Date.now())} · Sağlık Puanı: **${puan}/100** · Açık Bulgu: **${bulgular.length}** · Denetim: **${kayitlar.length}**`,
    '',
    '## Açık Bulgular',
    '',
    '| Katman | Önem | Etki | Alan | Bulgu | Yer | Modül |',
    '|---|---|---:|---|---|---|---|',
    ...bulgular.map((b) => `| ${b.guven === 'inceleme' ? 'Radar' : 'Kesin'} | ${ONEM[b.onem]?.[0] ?? b.onem} | ${b.puan} | ${b.alan} | ${b.baslik.replace(/\|/g, '/')} | \`${b.satir ? `${b.yer}:${b.satir}` : b.yer}\` | ${modulAdi(b.modul)} |`),
    '',
    '## Ayrıntılar, Donanım Açıklaması ve İstisna Notları',
    '',
    ...bulgular.slice(0, 120).map((b, i) => `### ${i + 1}. [${b.guven === 'inceleme' ? 'RADAR' : 'KESİN'} · ${b.alan}] ${b.baslik}\n- **Yer:** \`${b.satir ? `${b.yer}:${b.satir}` : b.yer}\`\n- **Kanıt:** \`${(b.kanit || '').split('\n')[0]}\`\n- **Donanım/OS:** ${b.donanim || b.anlam}\n- **Bağlam & İstisna Notu:** ${b.istisna_notu || '-'}\n- **Çözüm:** ${b.cozum}\n`),
  ];
  return s.join('\n');
}

export function html({ bulgular, kayitlar, modulAdi, toplamSatir = 2500 }) {
  const puan = saglikPuani(bulgular, toplamSatir);
  const satirlar = bulgular.map((b) => `<tr>
    <td><span class="g ${kacir(b.guven || 'kesin')}">${b.guven === 'inceleme' ? 'Radar' : 'Kesin'}</span></td>
    <td><span class="b ${kacir(b.onem)}">${kacir(ONEM[b.onem]?.[0] ?? b.onem)}</span></td>
    <td>${kacir(b.puan)}</td>
    <td><code>${kacir(b.alan)}</code></td>
    <td><b>${kacir(b.baslik)}</b><br><small>${kacir(b.istisna_notu || b.cozum)}</small></td>
    <td><code>${kacir(b.satir ? `${b.yer}:${b.satir}` : b.yer)}</code></td>
    <td>${kacir(modulAdi(b.modul))}</td>
  </tr>`).join('');
  return `<!doctype html><html lang="tr"><head><meta charset="utf-8"><title>Code Workbench v2 Raporu</title>
<style>body{font:13px/1.5 "Segoe UI",sans-serif;background:#070612;color:#e5e2f5;max-width:1240px;margin:28px auto;padding:0 18px}
h1{color:#fff;margin-bottom:4px}table{width:100%;border-collapse:collapse;margin-top:16px}th,td{padding:8px 10px;border-bottom:1px solid #241f42;text-align:left;vertical-align:top}
th{color:#a89ec9;background:#110d24}.b,.g{padding:2px 7px;border-radius:3px;font-weight:700;font-size:11px}.kritik{background:#c4163a;color:#fff}
.yuksek{background:#3d240b;color:#f08f24}.orta{background:#332f11;color:#f2e27e}.dusuk{background:#0e253d;color:#59b4ff}
.kesin{background:#471226;color:#ffd4df}.inceleme{background:#241654;color:#d6c4ff}small{color:#9e98b8}code{color:#cbb8ff}</style></head>
<body><h1>Code Workbench v2 — İki Katmanlı Mühendislik Raporu</h1>
<p>Tarih: ${kacir(tarihSaat(Date.now()))} · Sağlık Puanı: <b>${puan}/100</b> · Açık Bulgu: <b>${bulgular.length}</b> · Toplam Denetim: <b>${kayitlar.length}</b></p>
<table><thead><tr><th>Katman</th><th>Önem</th><th>Etki</th><th>Alan</th><th>Bulgu &amp; Bağlam & İstisna Notu</th><th>Yer</th><th>Modül</th></tr></thead><tbody>${satirlar}</tbody></table></body></html>`;
}

export const json = ({ bulgular, kayitlar, toplamSatir = 2500 }) => JSON.stringify({ arac: 'Code Workbench', surum: '2.0.0', olusturulma: new Date().toISOString(), saglik_puani: saglikPuani(bulgular, toplamSatir), bulgular, kayitlar }, null, 2);

export function sarif({ bulgular }) {
  const kurallar = [];
  for (const b of bulgular) if (!kurallar.some((k) => k.kural === b.kural)) kurallar.push(b);
  const duzey = (b) => ((b.guven || 'kesin') === 'kesin' && (b.onem === 'kritik' || b.onem === 'yuksek') ? 'error' : b.onem === 'orta' || b.onem === 'yuksek' ? 'warning' : 'note');
  return JSON.stringify({
    $schema: 'https://json.schemastore.org/sarif-2.1.0.json',
    version: '2.1.0',
    runs: [{
      tool: { driver: { name: 'Code Workbench', version: '2.0.0', rules: kurallar.map((b) => ({ id: b.kural, shortDescription: { text: b.en_baslik || b.baslik }, fullDescription: { text: b.anlam }, help: { text: b.cozum }, defaultConfiguration: { level: duzey(b) } })) } },
      results: bulgular.filter((b) => b.yer).map((b) => ({ ruleId: b.kural, level: duzey(b), message: { text: `[${(b.guven || 'kesin').toUpperCase()}] ${b.baslik}. ${b.anlam}` }, locations: [{ physicalLocation: { artifactLocation: { uri: b.yer.replace(/\\/g, '/') }, region: { startLine: b.satir || 1 } } }] })),
    }],
  }, null, 2);
}
