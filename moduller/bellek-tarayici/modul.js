import { TARAMA_ALANLARI, taramaDenetimi, taramaEkrani } from '/cekirdek/tarama.js';

export default {
  ad: 'Bellek, RAM & GC',
  simge: 'M4 7h16v10H4zM8 7V4M12 7V4M16 7V4M8 20v-3M12 20v-3M16 20v-3M8 11h8v2H8z',
  sira: 10,
  bilgi: {
    ne: 'Kaynak kodda heap şişmesine, LOH (>85 KB) GC duraklamalarına, dispose edilmeyen kaynaklara, sınırsız önbelleklere ve stack-yerine-heap ayırmalarına yol açan bellek hatalarını yakalar.',
    alan: ['MEM'],
    sonuc: 'C#/.NET (record struct, ArrayPool, IDisposable, HttpClient, EF Core), JS/TS (V8 heap, timer/listener sızıntısı), Python ve Rust kurallarını birlikte denetler.',
  },
  alanlar: {
    klasor: { ne: 'Bellek ve GC analizi yapılacak proje klasörü.' },
    ...TARAMA_ALANLARI,
  },
  tamDenetim: taramaDenetimi,
  ekran: (k) => taramaEkrani(k, {
    bolumler: [
      ['dotnet', 'C# / .NET GC & Stack', { ne: 'StringBuilder, LOH tamponları, IDisposable using, new HttpClient(), erken .ToList(), boxing ve readonly record struct adaylarını tarar.', alan: ['MEM'] }],
      ['js', 'JS / TS / Node Heap', { ne: 'Sınırsız Map/Set/Array önbellekleri, temizlenmeyen setInterval, büyük dosya RAM okuma ve döngüde JSON deep-clone hatalarını tarar.', alan: ['MEM'] }],
      ['sistem', 'Rust & Python Bellek', { ne: 'Rust döngü içi .clone() ayırmaları, Python with olmadan dosya açma ve mutable default parametre tuzaklarını tarar.', alan: ['MEM'] }],
    ],
    bos: { baslik: 'Bellek, RAM & GC taramasına hazır', metin: 'Proje klasörünü seç ve Tara düğmesine bas. RAM sızıntısı, GC baskısı ve gereksiz heap ayırmaları listelenir.' },
  }),
};
