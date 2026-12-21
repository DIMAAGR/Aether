# AET-154 · Proveniência e variante AOSP Music

20/12/2026 · Inspeção estática na etapa C, sobre cf3902cc. Não houve download, instalação ou execução de APK novo.

## Repositório F-Droid

Nova conferência do índice fixado e dos arquivos locais, evidence-run `run-20261220-225225.fvjkDatw`, exit 0. O certificado do repositório, a assinatura de entry.json e SHA-256 do index-v2.json foram conferidos usando [compat_sources.catalog](../../../tests/differential/compat_sources.py). O JDK avisou sobre SHA1withRSA no certificado do repositório, como na análise anterior. Nenhuma verificação foi desativada.

**Fato novo:** a linha revisada da Fossify Calculator 1.4.0 corresponde exatamente ao APK de código 10 do índice assinado, incluindo tamanho de 7047681 bytes, SHA-256 do APK e impressão do signatário. A cópia original do mantenedor coincide com a publicada. Os quatro candidatos F-Droid existentes também coincidem. As origens de código-fonte e os arquivos de fonte previstos no índice assinado são os seguintes.

| Pacote | Repositório declarado | Arquivo de fonte | SHA-256 de fonte do índice |
|---|---|---|---|
| org.fossify.math | [FossifyOrg/Calculator](https://github.com/FossifyOrg/Calculator) | org.fossify.math_10_src.tar.gz | afcd81289121e72c5b3f49681c9ecc28c54da58f7a8bc76336e76967bd385d6b |
| org.fossify.notes | [FossifyOrg/Notes](https://github.com/FossifyOrg/Notes) | org.fossify.notes_13_src.tar.gz | c859abd363ebc551c55b165241501c88e484fc09b7892d7c34d2932e60e7f0f3 |
| com.darkempire78.opencalculator | [clementwzk/OpenCalc](https://github.com/clementwzk/OpenCalc) | com.darkempire78.opencalculator_53_src.tar.gz | 91fdf1739340908cff34e76ea2b8182328eb108781097264cd4b30c87644c82f |
| org.fdroid.fdroid | [fdroid/fdroidclient](https://gitlab.com/fdroid/fdroidclient) | org.fdroid.fdroid_2000053_src.tar.gz | 1206e264d0385fd06e53b0ad6b3cd9991057ec44e16d29cdb8f37b79d93aa1b1 |
| org.fossify.musicplayer | [FossifyOrg/Music-Player](https://github.com/FossifyOrg/Music-Player) | org.fossify.musicplayer_19_src.tar.gz | f44774a3e9a35e237b38db229887986999cc4a40990b8b9f5376e10c67adfb1a |

As fontes ainda não foram baixadas nem comparadas a builds reproduzidos. O índice autentica a versão publicada e os digests; o histórico de compilação ainda exige revisão. A comparação é com o índice cacheado, cujo digest está fixado, sem selecionar versões recentes automaticamente. Para reproduzir a conferência sobre os arquivos preexistentes a partir da raiz, usar evidence-run com a máscara original restaurada:

```sh
aet154_mask=$(umask)
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$aet154_mask" python3 -B - <<'PY'
import json, sys
from unittest.mock import patch
sys.path.insert(0, 'tests/differential')
import compat_sources as s
records = [r for r in json.load(open('tasks/evidencias/154/catalog.json'))
           if r['package'] != 'com.android.music']
records.insert(0, dict(
    package='org.fossify.math',
    sha256='7c5443c22d6d62c67dfe80df33ea9161ff0fa440f92590bcb45d7008b57613ed',
    signers=['affdb124d3f4720c2f98dbca9eacba0514fba4306e20a2786c861c3c0d6ff292']))
assert (s.CACHE / 'entry.jar').is_file() and (s.CACHE / 'index-v2.json').is_file()
with patch.object(s, 'FOSS', [r['package'] for r in records]):
    packages = s.catalog()
for r in records:
    name = r['package']
    version = packages[name]['versions'][r['sha256']]
    assert version['manifest']['signer']['sha256'] == r['signers']
    path = (s.ROOT / 'target/differential/installed-org.fossify.math/org.fossify.math.apk'
            if name == 'org.fossify.math' else s.CACHE / (name + '.apk'))
    assert path.is_file() and not path.is_symlink()
    assert s.digest(path) == r['sha256'] and path.stat().st_size == version['file']['size']
    print(name, version['manifest']['versionCode'], version['manifest']['versionName'],
          version['file']['size'], version['src']['sha256'], version['src']['size'])
PY
```

## Music clássico oficial

Foi examinado apenas o repositório oficial `platform/packages/apps/Music` do AOSP, via HTTPS validado, usando curl. A primeira tentativa por urllib falhou na validação do certificado local (evidence-run `225130.F2KYnygM`), sem desativá-la. A consulta de tags e manifestos por commit imutável com curl passou (evidence-run `225153.URIIlvrJ`, exit 0); o levantamento complementar de fonte e build passou (`225249.kiE4BjQh`, exit 0).

| Tag Android | Commit oficial | Manifesto min/alvo | Launcher declarado |
|---|---|---|---|
| 8.1.0_r1 | [665c89e41b271fb9e6a7067bc15263100799065e](https://android.googlesource.com/platform/packages/apps/Music/+/665c89e41b271fb9e6a7067bc15263100799065e/AndroidManifest.xml) | 8/24 | MusicBrowserActivity |
| 9.0.0_r1 | [4594ce68b5eef9ff81d4175bc72539fa8dcce2cc](https://android.googlesource.com/platform/packages/apps/Music/+/4594ce68b5eef9ff81d4175bc72539fa8dcce2cc/AndroidManifest.xml) | 19/24 | MusicBrowserActivity |
| 10.0.0_r1 | [790ed24f0782e8af819f473a3e4dd5476c1cf6d2](https://android.googlesource.com/platform/packages/apps/Music/+/790ed24f0782e8af819f473a3e4dd5476c1cf6d2/AndroidManifest.xml) | 19/28 | ausente |
| 11.0.0_r1 | [d091d36842d2c2e069e59fbcdac4a5c26b69a831](https://android.googlesource.com/platform/packages/apps/Music/+/d091d36842d2c2e069e59fbcdac4a5c26b69a831/AndroidManifest.xml) | 19/29 | ausente |
| 12.0.0_r1 | [b0bad143ea3cae2db77ad506d55b29b75c9a1dda](https://android.googlesource.com/platform/packages/apps/Music/+/b0bad143ea3cae2db77ad506d55b29b75c9a1dda/AndroidManifest.xml) | 19/29 | ausente |
| 13.0.0_r1 | [4bddb551a7853b6ed58025dff00452a496c23ff1](https://android.googlesource.com/platform/packages/apps/Music/+/4bddb551a7853b6ed58025dff00452a496c23ff1/AndroidManifest.xml) | 19/30 | ausente |
| 14.0.0_r1 | [fbc2ea17b74d433a0465d3515b400825426ea8ba](https://android.googlesource.com/platform/packages/apps/Music/+/fbc2ea17b74d433a0465d3515b400825426ea8ba/AndroidManifest.xml) | 19/30 | ausente |
| 15.0.0_r1 | [c119d5a52f80289c7f939746ddc31c8bcee2a3ca](https://android.googlesource.com/platform/packages/apps/Music/+/c119d5a52f80289c7f939746ddc31c8bcee2a3ca/AndroidManifest.xml) | 19/30 | ausente |

A tag 9.0.0_r1 é o candidato clássico navegável mais recente **entre as oito tags amostradas**, não uma busca exaustiva de todas as revisões. O fonte possui interface MusicBrowserActivity e MediaPlaybackService; o manifesto declara WRITE_SETTINGS, SYSTEM_ALERT_WINDOW, WAKE_LOCK, INTERNET, READ_PHONE_STATE, READ/WRITE_EXTERNAL_STORAGE e BROADCAST_STICKY. O build oficial é um módulo Java por Android.mk, SDK current e ProGuard. A licença presente é Apache 2.0. As permissões especiais e target 24 são bloqueios no perfil AET-062 atual, junto com o namespace de plataforma. Um APK autoassinado de mesma fonte manteria esses bloqueios. Não elevar target, modificar manifesto ou substituir chave automaticamente: isso produziria novo artefato a qualificar.

Fontes verificadas no commit 9.0.0_r1:

- [Android.mk](https://android.googlesource.com/platform/packages/apps/Music/+/4594ce68b5eef9ff81d4175bc72539fa8dcce2cc/Android.mk), SHA-256 975a7c427a2448c63f971d5f69a754b88d348c11fa5b063cc69c971cbd0d4a9e.
- [MusicBrowserActivity.java](https://android.googlesource.com/platform/packages/apps/Music/+/4594ce68b5eef9ff81d4175bc72539fa8dcce2cc/src/com/android/music/MusicBrowserActivity.java), SHA-256 94c3c8e2bb19258040f04b7399dc0cb1987c80d2fe3d215e57570f36b4501489.
- [MediaPlaybackService.java](https://android.googlesource.com/platform/packages/apps/Music/+/4594ce68b5eef9ff81d4175bc72539fa8dcce2cc/src/com/android/music/MediaPlaybackService.java), SHA-256 28e519425cec921d2f67c2b30b2398824dedbdf1a55246b00d7dafe6da76690c.
- Manifesto, SHA-256 5c9a7fb1a87c552546366c5d040edf23a4f6f6dc1f35bc0727511fe712e1f6b7.

No Android 15, [Android.bp](https://android.googlesource.com/platform/packages/apps/Music/+/c119d5a52f80289c7f939746ddc31c8bcee2a3ca/Android.bp) define app Java product_specific, licença Apache-2.0 e SDK current. O manifesto (SHA-256 4a4da1750b01f0bf467211c88f140a053e703df6b2a97ca868edeeb00ac02f2d) declara AudioPreview para VIEW e MusicPicker para GET_CONTENT de áudio ou PICK com MIME vnd.android.cursor.dir/audio. O AndroidManifest.xml do fonte tem min 19, enquanto o APK instalado na imagem fixada tem min 35; registrar a diferença de build, preservando os dados do APK efetivo. [AudioPreview.java](https://android.googlesource.com/platform/packages/apps/Music/+/c119d5a52f80289c7f939746ddc31c8bcee2a3ca/src/com/android/music/AudioPreview.java) (SHA-256 496e0a32bc94c49c7f19f8733db87bf5e4a23331a6bdd4cab848544647877e00) contém referências de MediaPlayer, MediaStore, AudioManager, setDataSource, callbacks e release; [MusicPicker.java](https://android.googlesource.com/platform/packages/apps/Music/+/c119d5a52f80289c7f939746ddc31c8bcee2a3ca/src/com/android/music/MusicPicker.java) (SHA-256 d491106a79055c5e0fbc5e49e63b64f7389e05b326099ecb554aae0515cf44ef) contém MediaStore. A fonte é referência de investigação, sem prova de equivalência do binário nem reprodução.

Reproduzir a inspeção da tag e manifesto usando apenas metadados e fonte oficial:

```sh
aet154_mask=$(umask)
~/.local/share/aether-context-tools/bin/evidence-run /bin/sh -c 'umask "$1"; shift; exec "$@"' sh "$aet154_mask" python3 -B - <<'PY'
import base64, hashlib, json, subprocess, xml.etree.ElementTree as ET
base = 'https://android.googlesource.com/platform/packages/apps/Music/+/'
ns = '{http://schemas.android.com/apk/res/android}'
def get(path):
    return subprocess.check_output(['curl', '--proto', '=https', '-fLsS', '--max-time', '20', base + path])
for version in ('8.1','9.0','10.0','11.0','12.0','13.0','14.0','15.0'):
    tag = 'android-' + version + '.0_r1'
    rev = json.loads(get('refs/tags/' + tag + '?format=JSON')[4:])['commit']
    data = base64.b64decode(get(rev + '/AndroidManifest.xml?format=TEXT'))
    root = ET.fromstring(data)
    launchers = [a.attrib[ns+'name'] for a in root.findall('./application/activity') +
                 root.findall('./application/activity-alias')
                 if any(f.find('action[@'+ns+'name="android.intent.action.MAIN"]') is not None
                        and f.find('category[@'+ns+'name="android.intent.category.LAUNCHER"]') is not None
                        for f in a.findall('intent-filter'))]
    print(tag, rev, hashlib.sha256(data).hexdigest(), root.find('uses-sdk').attrib, launchers)
PY
```

**Recomendação de recorte:** preservar Music.apk da imagem 35_r02, com digest e certificado da AET-118, como referência por VIEW/PICK, no perfil de laboratório da imagem. Para uma futura vaga navegável, o candidato oficial de Android 9 demanda aprovação do mantenedor, checkout completo das fontes/build fixados do Android 9, reprodução local da compilação com toolchain declarada, auditoria de permissões e compatibilidade do target, novo digest e assinatura da distribuição, e uma política de identidade separada compatível com a AET-062. O APK com.ishacker.android.music de terceiro continua com origem de publicação pendente. Nenhum APK clássico foi baixado, assinado ou executado.
