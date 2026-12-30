# Code Workbench

[English](README.md)

Kodundaki bellek, async, algoritma ve depolama sorunlarını arayan, çalışan programın RAM ve CPU'sunu izleyen, API'ne yük testi yapan Windows uygulaması.

[**Windows için indir**](https://github.com/yalnizkodlamaci/CodeWorkbench/releases/latest/download/CodeWorkbench-Setup.exe) · [Tanıtım sayfası](https://yalnizkodlamaci.com/code-workbench.html)

![Örnek bir C# projesinde bellek taraması](docs/ekran.webp)

Kurulum dosyası imzalı değil, Windows ilk açılışta uyarı gösterebilir.

**Sen de destek olmak istemez misin?** [Buradan başla](#sen-de-destek-ol).

## Ne yapar?

- **66 kural:** C#/.NET, JavaScript, TypeScript, Node, Rust ve Python. `async void`, `.Result` kilitlenmesi, her çağrıda `new HttpClient()`, döngü içinde sorgu, sınırsız önbellek, iç içe döngü, yarım kalabilecek JSON yazımı, eksik zaman aşımı ve ötekiler.
- **İki güven katmanı:** *Kesin* düpedüz hatadır. *Radar* kodun ne işe yaradığına bağlıdır, senden bakmanı ister. Dosyanın rolü tanınır; vendor, küçültülmüş ve üretilmiş dosyalar atlanır.
- **Her bulgu kendini anlatır:** satırı, CPU, RAM ve işletim sisteminde ne olduğu, kötü ve doğru kod, kuralın geçerli olmadığı durum.
- **Canlı RAM ve CPU:** çalışan bir Windows programının özel belleği, handle ve thread sayısı. Sızıntı mı yoksa olağan çöp toplama mı, onu da söyler.
- **API yük testi:** birden çok adres, ağırlıklarıyla. Saniyedeki istek, p50, p95, p99, 429 ve 5xx yanıtları, sunucunun belleği, önce ve sonra karşılaştırması.
- **Kod DNA'm:** en çok dört projeni okur, kısa bir `STYLE-DNA.md` ya da `AGENTS.md` yazar. Yapay zekâ senin tarzında yazar, eski hatalarını kopyalamaz.
- **Kararların hatırlanır:** bir bulguyu nedenini yazarak "bilinçli" say, projendeki `.codeworkbench.json` dosyasına kaydedilir.

## Yapay zekâ ile

`code-workbench.exe mcp` bilgisayarında bir MCP sunucusu açar. Claude Code, Cursor ve Antigravity bunu kullanabilir. Yapay zekâya giden raporlar İngilizcedir.

```json
{
  "mcpServers": {
    "code-workbench": {
      "command": "C:\\Users\\<adın>\\AppData\\Local\\Code Workbench\\code-workbench.exe",
      "args": ["mcp"]
    }
  }
}
```

| Araç | Ne verir |
|---|---|
| `codeworkbench_scan_dossier` | Bulgular ve her birini çürütecek sorular |
| `codeworkbench_xray` | Projenin tek sayfalık özeti: boyu, dilleri, dosya rolleri, sıcak noktalar, disk, ağ ve veritabanı sınırları |
| `codeworkbench_inspect_code` | Bulgunun çevresindeki satırlar |
| `codeworkbench_record_decision` | Gerekçeli kararı `.codeworkbench.json` dosyasına yazar |
| `codeworkbench_extract_style_dna` | Referans projelerinin tarz özeti |

## Komut satırı

```
code-workbench.exe tara C:\Projeler\uygulamam --en-az orta --ai-dossier rapor.md --json rapor.json --sarif rapor.sarif
```

`--en-az` sayılacak en düşük önemdir: `kritik`, `yuksek`, `orta`, `dusuk`. `--hazir` yalnızca `git add` ile hazırlanmış dosyalara bakar. Çıkış kodu: 0 temiz, 1 bulgu var, 2 çalıştırılamadı.

## Kaynaktan derlemek

Windows 10 ya da 11, güncel [Rust](https://rustup.rs) ve MSVC derleme araçları gerekir. WebView2 Windows 11'de hazır gelir. Node yalnızca yardımcı betikler içindir.

```
git clone https://github.com/yalnizkodlamaci/CodeWorkbench
cd CodeWorkbench
cargo test
cargo build --release
```

Program `target\release\code-workbench.exe` olarak çıkar.

`cekirdek/` Rust çekirdeği, `arayuz/` pencere ve ortak bileşenler, `moduller/` altındaki her klasör bir ekran ve onun kurallarıdır.

## Sen de destek ol

Bu programı buraya kadar tek kişi getirdi, yapılacak çok şey var. Kod yazman şart değil: kur, dene, bozulan yeri ya da yanlış çıkan bulguyu [bildir](https://github.com/yalnizkodlamaci/CodeWorkbench/issues).

Kolay başlangıçlar:

- **Yeni kural ekle.** Modülünün `arka.rs` dosyasında `kural!` ile tanımla, `cekirdek/bilgi_bankasi.rs` içinde açıkla. Açıklaması olmayan kural testte kalır.
- **Yanlış alarmı bildir.** Kuralın adını ve onu tetikleyen satırı yaz.
- **Arayüzü İngilizceye çevir.** Yazılar `moduller/*/modul.js` ve `arayuz/` içinde. Her kuralın İngilizce başlığı `cekirdek/bilgi_bankasi.rs` dosyasında hazır.

Depoyu fork'la, değişikliğini yap, `cargo test` geçsin, pull request yolla. Büyük bir işse önce issue aç, aynı şeyi iki kişi yapmasın.

## Gizlilik

Kodun bilgisayarında kalır. Kullanım bilgisi ya da hata kaydı gönderilmez; günlük `%APPDATA%\CodeWorkbench\gunluk.txt` dosyasındadır. Uygulama iki durumda internete çıkar: açılırken bu depodaki son sürüme bakar, bir de yük testi ve sağlık izleme için yazdığın adresleri çağırır. Bilgisayarının dışındaki bir adrese ilk istekten önce sorar.

## Sınırlar

- Kurallar metne bakar, kodunu çalıştırmaz. Radar bulguları yanılabilir, bu yüzden ayrı durur.
- Canlı ölçüm yalnızca aynı Windows bilgisayarındaki programlarda çalışır.

## Lisans

[GPL-3.0-or-later](LICENSE), © 2026 Metehan Öztürk
