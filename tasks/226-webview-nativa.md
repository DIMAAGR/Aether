# AET-226 — WebView sobre o WebKit do macOS

**Estado** · Investigação feita em 27/12/2026. Implementação aprovada em 27/12/2026. No laboratório, o mantenedor entrou com uma conta do Google pelo microG em 27/12/2026. Marco M07.5, trazida da [AET-181](181-web-integracao.md), que continua no M16 com o resto da integração web.

**Motivo** · O login do Google no microG cria uma `WebView` e o app fecha. [Evidência](evidencias/201/microg-login-sem-webview.txt). Bloqueia a [AET-201](201-contas-locais.md).

## O que o login precisa

Lido no [`LoginActivity`](https://github.com/microg/GmsCore/blob/v0.3.19.252432/play-services-core/src/main/java/org/microg/gms/auth/login/LoginActivity.java) do microG:

- abrir `accounts.google.com/EmbeddedSetup` com JavaScript;
- responder às chamadas que a página faz ao objeto `mm`, na mesma instrução;
- ao fim, ler o cookie `oauth_token`, que o microG troca pela conta.

## Caminhos comparados

| Caminho | Resultado |
| --- | --- |
| Navegador padrão | Abre a página, mas não conclui. O cookie fica no navegador, o objeto `mm` não existe nele e a página não tem endereço de volta para o app. Ler os cookies do navegador do usuário está fora de questão |
| **WebKit do macOS** em janela do Aether | Recomendado. Provado abaixo o que era incerto |
| WebView do Android | Extraída da imagem local, não executada. Chromium 124.0.6367.219, 208 MB em dois APKs, biblioteca de 134 MB alinhada a 16 KiB. Os renderizadores são serviços isolados e externos, com biblioteca estática compartilhada. É do Google e não pode ser redistribuída sem avaliação. Fica como reserva |

## Provado em 27/12/2026

Sem conta, sem janela e com armazenamento descartável. macOS 27.0, M3.

- O Google serviu a página de login completa ao WebKit (HTTP 200), com o agente do microG e também com o do Mac. [Imagem](evidencias/226/login-no-webkit.png).
- A página chamou `mm` 27 vezes, incluindo `showView`.
- O host lê os cookies da página por `WKHTTPCookieStore`.
- O host responde ao JavaScript na mesma instrução, inclusive quando a resposta demora 50 ms. Custo de 0,036 ms por chamada, em uma rodada.
- Memória em uma página local simples, em uma rodada: cerca de 22 MB nos três processos do WebKit.

Provas em [`tests/fixtures/web-probe`](../tests/fixtures/web-probe).

**Não provado.** Login até o fim, verificação em duas etapas, chaves de acesso, chegada do `oauth_token` e memória da página do Google. O Google pode recusar depois do e-mail.

## Desenho

Decisão e alternativas na [ADR 114](../docs/decisions/decisoes.md#adr-114--webview-sobre-o-webkit-do-macos).

| Parte | Onde | O que faz |
| --- | --- | --- |
| Provedor | `src/subsystems/android/web/provider` | Pacote `org.aether.webview`, sem tela e sem permissão, construído do código do repositório. Suas classes rodam no processo do app |
| Registro | `facades`, `package/authority` | `webviewupdate` responde o provedor. `android.software.webview` só existe com o provedor instalado e conferido por SHA-256 |
| Canal | `src/subsystems/android/web` | Códigos próprios no serviço `webviewupdate`. A política do Android recusa um serviço de nome desconhecido. Mensagens numa só direção, em ordem, com tipo, página, pedido e JSON. Texto longo vai em pedaços |
| Janela | `src/platforms/macos/web_pages.swift` | `aether-web.dylib`, com o `WKWebView` dentro da janela do app. A janela só abre a biblioteca no primeiro uso |

- **Espera.** Uma leitura síncrona, como `getCookie`, espera no app. A autoridade da sessão nunca espera. Se a janela acabar, quem espera recebe vazio.
- **Ponte.** O objeto do app vira um objeto da página. A chamada usa `prompt()` com um prefixo secreto por página, e o app responde por reflexão só a métodos com `@JavascriptInterface`.
- **Rede.** Sem `INTERNET`, a página da rede é recusada antes do WebKit e bloqueada dentro dele. `file:` é recusado.
- **O próprio Mac.** `localhost` e os endereços de loopback são recusados em qualquer escrita (`0x7f.1`, um número só, IPv6). Um nome público que resolve para o Mac não é coberto quando o app tem `INTERNET`.
- **Dados.** Descartáveis: acabam com a janela. Guardar por app fica para depois.
- **Lugar da página.** Atrás da imagem do app, que o provedor abre só na área da `WebView`. O app desenha por cima dela.
- **Clique e rolagem.** O evento vai ao app, e a página o recebe quando a `WebView` o aceita. A rolagem da página volta ao app em `getScrollY` e `onScrollChanged`, e `scrollTo` do app rola a página.
- **Busca.** `findAllAsync`, `findNext` e `clearMatches`, com contagem. As marcas não mudam o documento.
- **Limites conhecidos.** Desenhar a página num `Canvas`, `postWebMessage`, escolha de arquivos, baixar arquivos e serviço em segundo plano não são atendidos nesta versão.

### Matriz da primeira bateria

| Caso | Esperado |
| --- | --- |
| Página local por `loadDataWithBaseURL` | `onPageStarted`, `onPageFinished`, título e conteúdo na tela |
| Clique e texto na página | O app recebe os dois pela ponte |
| Ponte nos dois sentidos | Texto, número e booleano; `evaluateJavascript` devolve JSON |
| Voltar | `canGoBack`, `goBack` e a página anterior |
| Cookie | O app lê o que gravou, e o apagar funciona |
| Mudar tamanho e esconder | A página acompanha a área da `WebView` |
| Fechar | Sem processo de página sobrando |
| Negativo: sem `INTERNET` | Erro de rede, nenhuma conexão |
| Negativo: `file:` | Recusado |
| Negativo: método sem `@JavascriptInterface` | Indefinido na página |
| Negativo: cookie de outro app | Vazio |
| Negativo: sem provedor instalado | Igual a hoje |

## Resultado em 27/12/2026

QuickCore no perfil de laboratório, build `counter-audit` sobre 0.23.53+211, macOS 27.0, M3. Os apps instalados do mantenedor continuam na versão anterior, sem esta parte.

| Prova | Resultado |
| --- | --- |
| App de teste com `INTERNET`, [`webview-probe`](../tests/fixtures/webview-probe) | 25 de 25, mais clique, tecla e apagar dentro da página. Também com a janela em foco |
| O mesmo app sem `INTERNET` | 26 de 26, mais clique e teclado |
| Sem o provedor instalado | O app vê um aparelho sem WebView, como antes |
| Biblioteca do WebKit, por [`library.swift`](../tests/fixtures/web-probe/library.swift) | 79 de 79 |
| Testes unitários da biblioteca Rust | 1374 passaram, nenhum falhou, 21 ignorados |
| Fechar | Nenhum processo do WebKit restante, em duas conferências |
| App que não usa página (Clock), com e sem o provedor, 6 e 6 alternados | Primeiro quadro em 2245 ms (2150 a 2406) e 2233 ms (2147 a 2402). Janela com 64,0 e 64,5 MB. Nenhum processo do WebKit. Sem diferença mensurável |
| microG até a página de login do Google | 3 de 4 aberturas. [Imagem](evidencias/226/microg-login.png). A quarta falhou antes de qualquer página, porque a tela do Mac bloqueou |

Memória do WebKit com a página do Google aberta, em uma leitura de RSS: 106 MB no conteúdo, 24 MB na GPU e 20 MB na rede. RSS conta páginas compartilhadas mais de uma vez.

**Login feito pelo mantenedor, uma vez, em 27/12/2026, 15h41**, na janela normal e com o mouse. O Aether guardou uma conta `com.google` do microG. Nenhum dado da conta foi lido ou registrado aqui. A conta continua depois de reabrir o app, conferido pelo mantenedor. Não verificado: a renovação do token, a verificação em duas etapas e as chaves de acesso.

**Cinco tentativas anteriores fecharam a janela.** Nas três com registro, a primeira falha foi `Failed to get EGL_DEFAULT_DISPLAY`: o comando trocava o `HOME` pelo do laboratório sem definir `ANDROID_HOME`, e a build de desenvolvimento procura a ANGLE em `$HOME/Library/Android/sdk`. Com e sem a variável, uma execução de cada: sem ela falha, com ela abre. Falta trocar o fechamento por um aviso que diga o que não foi encontrado.

Diálogo do app sobre a página: aparece inteiro, a página escurece junto, a tecla não chega à página e o clique fora fecha o diálogo sem atingi-la. Provado no app de teste, build de laboratório de 27/12/2026, 15h22.

Pacote sem tela inicial não ganha mais ícone no macOS, como no Android. Vale para qualquer pacote. Conferido na instalação e na atualização, com um app comum como controle.

Defeitos que as provas acharam, já corrigidos:

- Um serviço Binder com nome próprio é recusado pela política do Android, e isso impedia **qualquer** app de abrir. O canal passou para códigos próprios em `webviewupdate`. A política não mudou.
- O WebKit conectava a um servidor do próprio Mac antes de aplicar o bloqueio. Agora nenhuma das 14 formas de pedido testadas chega a ele.
- Sem `INTERNET`, a página escrita pelo próprio app era recusada pelo endereço que declara.
- Depois de voltar numa mesma página, a navegação seguinte saía sem consultar o app.
- Sem `INTERNET`, o app não era consultado antes da recusa.

## Página atrás da imagem do app, 28/12/2026

Build 0.23.65+223, laboratório, janela sem foco. A Wikipedia da Play Store foi o app que mostrou os defeitos.

| Prova | Resultado |
| --- | --- |
| Biblioteca do WebKit, `library.swift` | Todos os casos passam, com os novos de clique, rolagem e busca |
| `webview-probe` com `INTERNET` | 25 de 25, em 26 aberturas seguidas |
| `webview-probe` sem `INTERNET` | 26 de 26, em uma abertura |
| Wikipedia, artigo | Rolagem, sumário, prévia de link, imagem em galeria, busca com 70 de 137, idiomas, tema escuro, salvar. O app desenha barra e painéis sobre a página |

Defeitos achados e corrigidos:

- A posição da página somava a rolagem, e ela saía da tela.
- `getTitle` podia vir vazio em `onPageFinished`, e `canGoForward` podia atrasar em relação a `getUrl`. Uma falha em 8 aberturas e uma em 12 antes da correção.
- A página escurecia ao receber foco por tecla. O Chromium desliga esse realce, e agora o provedor também.
- A altura nova da página não redesenhava a `WebView`, e o app só voltava ao ponto de leitura depois da primeira rolagem.

As fotos juntam a imagem do app e a da página. Não são uma captura da tela do macOS. **Não verificado nesta versão:** janela em foco com teclado e trackpad reais, login do microG, consumo de memória e CPU ao rolar. `shouldInterceptRequest` não era consultado nesta versão.

**Falta.**

- Renovação do token. O uso por outro app está na [AET-201](201-contas-locais.md).
- Markor: não há APK dele no laboratório.
- O aspecto da página depois de mudar o tamanho da janela: o clique chegou ao botão certo, mas não há foto.
- Decidir como o provedor chega ao usuário final. Hoje é instalado à mão, no laboratório.
- Nome público que resolve para o Mac, com `INTERNET`.

### Letra padrão e foto de teste · 28/12/2026 (0.23.66+224)

- Página sem fonte declarada usa letra sem serifa, como no Android. A folha tem especificidade zero, e qualquer regra da página prevalece. Dois casos novos na biblioteca.
- A foto do roteiro ignorava a cor atrás de uma página transparente e sugeria um defeito que a janela não tem. Corrigida só a foto.

## O app responde aos pedidos da página (0.23.68+226)

O AnkiDroid mostrou a falta: o cartão pede `file:///android_asset/…` a partir de uma página em `http://127.0.0.1:porta/`, servida pelo próprio app.

| Pedido da página | Quem responde |
| --- | --- |
| Qualquer endereço, quando o app declara `shouldInterceptRequest` | O app primeiro, depois as linhas abaixo |
| `file:///android_asset/` e `android_res` | Os arquivos do APK, só em página escrita pelo app ou aberta de um arquivo |
| Outro `file:` e `content:` | O app, se `AllowFileAccess` e `AllowContentAccess` permitem. Nunca um arquivo do Mac |
| `localhost` e `127.0.0.1` | O processo do app. O Mac continua inalcançável |
| O resto | A rede, com as regras de internet de antes |

**Como funciona.**

- Sem `shouldInterceptRequest` e sem página do próprio aparelho, `http` e `https` seguem no WebKit, sem custo novo.
- Com um deles, `WKURLSchemeHandler` recebe os pedidos. O WebKit não aceita isso para `http` pela API pública: a recusa de `handlesURLScheme` é trocada só enquanto a página é criada. O aviso de redirecionamento e o registro de esquema seguro também são privados. É um risco a cada versão do macOS, coberto por `library.swift`.
- O WebKit reserva `file:`. Dentro dele os arquivos do app têm outro nome, `aether-file:`, trocado de volta em tudo que o app vê.
- A proteção entre sites continua no WebKit. A pergunta prévia (`OPTIONS`) e os cookies ficam com o Aether, que não os manda a outro site.
- A área da página atravessa a camada de uma view acima dela. Usa `punchHole`, a operação do `SurfaceView`. O ART a esconde do provedor, e a política não mudou: o lançador do Aether oferece essa única operação.

**Provas.** `library.swift` passa inteira, com 13 casos novos, entre eles página de outro site fechada e método e corpo entregues. No laboratório, o AnkiDroid mostra a prévia, a revisão e as estatísticas, e a Wikipedia abre artigo e imagens pelo caminho novo.

**Limites.** Corpo `Blob` chega vazio. `SameSite` do cookie não é lido. `WebSocket` não passa pelo app. Uma página que mostra o texto literal `aether-file:` o veria trocado. Custo por pedido não medido. Login do microG não repetido.

## Critérios de aceite

- [x] Página local em app de teste: carregar, clicar, digitar, voltar e ponte JavaScript nos dois sentidos.
- [x] Negativos: app sem `INTERNET`, esquema recusado, cookie de outro app e método não atendido.
- [ ] Página acompanha tamanho, rolagem, foco e fechamento da janela.
- [x] App que não usa `WebView` abre sem processo nem custo novo, medido antes e depois.
- [x] microG chega à página de login. O login é feito pelo mantenedor.
- [ ] Markor abre a prévia.
- [x] Avaliar no [Settings](182-configuracoes-android.md) a limpeza dos dados da web por app. Nada a expor agora, porque os dados acabam com a janela. Volta quando forem guardados.
- [x] ADR com a escolha. [ADR 114](../docs/decisions/decisoes.md#adr-114--webview-sobre-o-webkit-do-macos).
