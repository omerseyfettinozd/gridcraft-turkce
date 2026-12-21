# GridCraft Türkçe

Türkçe Excel formül adlarıyla çalışan bir [GridCraft](https://github.com/storytold/gridcraft) çatalı. Android telefon ve tablet için APK olarak derlenir.

Bu **resmi olmayan** bir sürümdür; ArtCraft ekibi tarafından yapılmadı, desteklenmiyor. Microsoft ile de bir ilgisi yoktur.

## Neler eklendi

- **Türkçe formüller:** `=TOPLA(1,5;2,5)`, `=EĞER(A1>3;"Evet";"Hayır")`, `=DÜŞEYARA(...)`, `=ÇAPRAZARA(...)`. Toplam 444 işlevin Türkçe adı; adı Excel'de de İngilizce olanlar aynen kalır.
- Türkçe ayırıcılar (`;` ve ondalık `,`), `DOĞRU`/`YANLIŞ`, `#YOK`, `#SAYI/0!`, `#AD?` gibi hata değerleri, `#Tümü` gibi tablo belirteçleri.
- `İ/I/ı/i` farkı sorun çıkarmaz; otomatik tamamlama ve "İşlev Ekle" araması Türkçe adlarla çalışır.
- **Dosyalar Excel'de açılır:** xlsx içine formüller standart İngilizce biçimde (`SUM`, `_xlfn.XLOOKUP`) yazılır; Türkçe Excel bunları yine Türkçe gösterir.
- **Android uygulaması:** telefon klavyesiyle yazma ve silme, iki parmakla kaydırma, dosya açma ve kaydetme.

Türkçe arayüz, telefonun dili Türkçeyse kendiliğinden seçilir.

## Kurulum

[Releases](../../releases) sayfasından `gridcraft-tr.apk` dosyasını indirip kurun (arm64, Android 8 ve üstü). "Bilinmeyen kaynaklardan yükleme" izni gerekir.

## Kaynaktan derleme

Gerekenler: Rust (`rustup target add aarch64-linux-android`), Android SDK (build-tools ve platform), NDK, JDK.

```bash
APK_KEYSTORE=/yol/anahtar.jks APK_KEYSTORE_PASS=parola apps/gridcraft-android/build-apk.sh
```

Anahtar verilmezse imzasız APK üretilir.

## Bilinen eksikler

- İşlev açıklamaları İngilizce, sayfa adı `Sheet1`.
- Dizi sabitlerindeki sütun ayırıcısı (`\`) gerçek Türkçe Excel'de doğrulanmadı.
- Android'de sistem panosu, yazdırma ve bağlantı açma yok.
- Fiziksel klavyede harflerin çift yazılabildiği bir durum `adb` testinde görüldü, henüz çözülmedi.

## Kaynak ve lisans

[storytold/gridcraft](https://github.com/storytold/gridcraft) (`22f1291`) tabanlıdır. Android kabuğu [kanaaka/gridcraft-android](https://github.com/kanaaka/gridcraft-android) projesinden uyarlanmıştır. MIT veya Apache-2.0 ([LICENSE-MIT](LICENSE-MIT), [LICENSE-APACHE](LICENSE-APACHE)); ayrıntılar [NOTICE](NOTICE) dosyasında.
