# Prova de heap baixo com provisionamento no macOS ARM64

O ART original pediu 64 MiB a partir de `0x10000000`. A prova isolada usa o mesmo intervalo, ARM64 nativo, páginas de 16 KiB e SIP ativo. O teste com as flags do Wine confirmou o `__PAGEZERO` de 8 GiB e a posição do cache do dyld. A reserva baixa ainda depende de uma execução com o entitlement autorizado. Esta rota é opcional. A investigação principal continua com a arena alta e uma variante do ART. [AET-023](../../tasks/023-dex-interpretado.md) · [AET-024](../../tasks/024-alternativas-art.md) · [Heap alto](art-high-heap.md)

## Autorização por conta

| Entitlement | Evidência upstream | Situação para a prova |
| --- | --- | --- |
| `com.apple.developer.cross-architecture-support` | Usado no loader do Wine. O mantenedor indica o Apple Developer Program. | A conta precisa oferecer a capability e gerar um perfil que inclua o entitlement. |
| `com.apple.developer.cross-architecture-support-unmanaged` | O mantenedor indicou a modalidade gratuita. Outro desenvolvedor relatou que a capability estava indisponível no portal e no Personal Team do Xcode. | Sem fluxo confirmado para obtenção local. O script aceita a variante caso um perfil Apple a autorize. |

O portal da Apple descreve o fluxo geral de App IDs e perfis. A documentação específica do Wine foi indicada na discussão pós-merge, mas o acesso web à wiki foi recusado durante a investigação. A documentação pública da Apple consultada não confirmou a disponibilidade da capability para qualquer conta paga nem a emissão do perfil por Personal Team. [Discussão dos entitlements](https://list.winehq.org/hyperkitty/list/wine-devel@list.winehq.org/thread/CKG5CEN2BE5VRXZ7O7NX4YUSBH3247WH/) · [Wiki indicada pelo Wine](https://gitlab.winehq.org/wine/wine/-/wikis/MacOS-Building/ARM64-Provisioning-Profiles) · [Capabilities do macOS](https://developer.apple.com/help/account/reference/supported-capabilities-macos/)

## Etapas na conta Apple

1. Entre em **Certificates, Identifiers & Profiles** com a conta da equipe. Em **Identifiers**, registre um App ID explícito, por exemplo `dev.aether.low4gprobe`, em **App IDs → App**. Em **Capabilities** ou **Capability Requests**, procure **Cross-architecture Compatibility Framework**. Ative a opção, se estiver disponível, e salve. Se estiver ausente, a etapa depende da disponibilidade na sua equipe. Com Personal Team, confira também **Signing & Capabilities → + Capability** em um target macOS no Xcode, se já estiver instalado. [Registro de App ID](https://developer.apple.com/help/account/identifiers/register-an-app-id/) · [Ativação de capabilities](https://developer.apple.com/help/account/identifiers/enable-app-capabilities/)
2. Crie uma identidade **Apple Development** com chave privada no Chaves deste Mac. Com Xcode instalado, use **Xcode → Settings → Accounts → equipe → Manage Certificates → + → Apple Development**. Pelo portal, gere uma CSR no **Acesso às Chaves → Assistente de Certificado → Solicitar um Certificado de uma Autoridade Certificadora** e use **Certificates → + → Apple Development**. Baixe e abra o `.cer` no mesmo Mac que gerou a CSR. As Command Line Tools existentes são suficientes para compilar e assinar a prova depois que a identidade estiver no Chaves. [Certificados](https://developer.apple.com/help/account/certificates/certificates-overview/) · [Criar uma CSR](https://developer.apple.com/help/account/certificates/create-a-certificate-signing-request/)
3. Em **Devices**, registre o M3 usando o **Provisioning UDID** exibido em **Informações do Sistema → Hardware**. Depois, em **Profiles → + → Mac App Development**, selecione o App ID, o certificado Apple Development e o M3. Gere e baixe o `.provisionprofile`. [Registro do Mac](https://developer.apple.com/help/account/devices/register-a-single-device/) · [Perfil de desenvolvimento](https://developer.apple.com/help/account/provisioning-profiles/create-a-development-provisioning-profile/)
4. Deixe o perfil baixado em um caminho local e informe esse caminho ao responsável pela execução. Se usou outro App ID, informe também o bundle ID. O certificado e sua chave privada ficam no Chaves. [Formato do perfil e do bundle](https://developer.apple.com/documentation/technotes/tn3125-inside-code-signing-provisioning-profiles)

## Reprodução

```sh
tests/differential/art-layout-macos.sh
```

Com um perfil autorizado e a identidade instalada, use o nome exato ou a impressão do certificado mostrada por `security find-identity -v -p codesigning`.

```sh
AETHER_PROVISIONING_PROFILE="$HOME/Downloads/AetherLow4G.provisionprofile" \
AETHER_CODESIGN_IDENTITY='Apple Development: nome da identidade' \
tests/differential/art-layout-macos.sh --provisioned
```

Se o App ID registrado for diferente, passe `AETHER_PROBE_BUNDLE_ID`. O script verifica validade, App ID explícito e a presença do entitlement no perfil. Depois embute o perfil em `Contents/embedded.provisionprofile`, assina o `.app`, verifica o bundle e executa o binário ARM64 diretamente. O bundle temporário com o perfil é removido ao final. A verificação local da assinatura é uma etapa separada da aceitação em execução pelo macOS.

A prova positiva exige mapeamento de 64 MiB no intervalo baixo, leitura e escrita em todas as páginas, proteção efetiva `RW → R → RW`, liberação e cache do dyld fora da reserva. Se o kernel aceitar o mapeamento fixo mas recusar a preferência, o resultado orienta a seleção de endereços no backend. Uma implementação no runner depende também de evidência de propriedade do intervalo, integração com W^X e regressões. A execução de DEX segue como etapa posterior à prova isolada. [ADR 015](../decisions/decisoes.md#adr-015--endereços-baixos-do-heap-art)
