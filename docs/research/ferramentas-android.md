# Integração futura com ferramentas Android

**Objetivo.** Um desenvolvedor usa a toolchain Android habitual para instalar, abrir, observar, depurar e limpar o estado de um app em uma sessão do Aether. Em Flutter, a experiência-alvo é a sessão aparecer como destino Android em `flutter devices` e responder a `flutter run -d <id-da-sessão>`. Essa experiência depende de provas com ferramentas reais e fica depois da primeira execução de APK próprio pela CLI.

## Evidência e hipóteses

**Confirmado em fonte.** O caminho Android do Flutter Tools usa ADB para instalação, parada e início de Activity, lê logs para descobrir o Dart VM Service e encaminha a conexão. Hot reload exige build Flutter em debug e conexão com o serviço Dart. Abrir um APK Flutter de release exercita engine, código Dart AOT, JNI e superfície, com requisitos distintos do fluxo de depuração. [Código do dispositivo Android no Flutter Tools](https://github.com/flutter/flutter/blob/master/packages/flutter_tools/lib/src/android/android_device.dart) · [Modos de build](https://docs.flutter.dev/testing/build-modes) · [ADB](https://developer.android.com/tools/adb)

**Hipótese.** Um transporte compatível com o subconjunto de ADB e serviços esperados pode permitir o fluxo com Flutter Tools sem modificações. Inventariar primeiro as operações, respostas e sinais de prontidão da versão fixada do SDK. Comparar uso de componentes upstream com adaptação própria. Um caminho direto pela CLI e conexão explícita ao Dart VM Service pode provar depuração antes da descoberta automática. Registrar as operações verificadas e as lacunas.

| Etapa proposta | Aceitação |
| --- | --- |
| CLI de desenvolvimento | Rodar uma fixture própria, seguir logs, observar status, repetir em estado limpo e testar renderização headless ou em janela conforme a fixture. |
| Descoberta e instalação | ADB descobre uma sessão autorizada, obtém as propriedades necessárias, instala o APK de teste, inicia e interrompe sua Activity com identidade estável. Operações fora do subconjunto retornam erro. |
| Logs e conexão | Logcat entrega mensagens da sessão e o encaminhamento autorizado torna o Dart VM Service acessível ao cliente local. Encerrar revoga o canal. |
| Flutter run e hot reload | Flutter Tools sem patches, numa versão fixada, descobre a sessão, instala e abre o APK Flutter de debug. O hot reload muda o conteúdo e mantém um estado observável, como um contador. DevTools se conecta e a sessão encerra sem canais órfãos. |
| JDWP e depuração nativa | Provar separadamente um breakpoint Java/Kotlin em app depurável e um breakpoint C/C++ com símbolos da fixture. Medir efeito do backend e da assinatura do runner. JDWP e Dart VM Service são serviços distintos. |
| Ferramentas e automação | Validar profiling CPU/GPU/memória, Network Inspector, perfis de resolução/densidade e testes headless/reset conforme o app e a ferramenta exigirem. Tratar cada integração como novo contrato de compatibilidade. |

**Fronteira de segurança.** Depuração entra por opção explícita, com sessão autorizada e escopo de app. Transporte, logs, encaminhamento e comandos precisam respeitar a identidade do cliente e as restrições de filesystem e rede do host. Testar negação entre sessões e limpeza de portas e recursos ao sair. Preferir uma interface de diagnóstico estreita antes de qualquer shell genérico. [Modelo de segurança e recursos](../engineering/engenharia.md#segurança-e-recursos)

**Questões abertas.** Qual subconjunto de ADB sustenta instalação e depuração com operações restritas? Quais requisitos de JIT, assinatura, gráficos e JNI do Flutter debug são representáveis no Mac? Quais ferramentas exigem APIs de sistema, suporte a profiling ou SDKs Android adicionais? O teste de um fluxo estabelece compatibilidade com aquele perfil e aquela versão da ferramenta. [Roadmap](../roadmap/roadmap.md)
