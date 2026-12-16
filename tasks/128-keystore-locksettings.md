# AET-128 — Custódia de LockSettings no M05

[Lote integrado do M05](evidencias/030-lote.md) · Importação interrompida no cliente vivo, recuperação e reabertura verificadas.

[Sessão protegida](evidencias/030-sessao-protegida.md) · Retirar temporários privados após validar o inventário com o ambiente sob lock. Verificados escrita interrompida antes da publicação, reabertura pelo SystemServer e transplante recusado no teste com dois proprietários. O lote integrado acrescentou os controles de importação, autenticação e revogação.

**Estado** — Concluída · [ADR 043](../docs/decisions/decisoes.md#adr-043--custódia-do-protetor-de-locksettings-por-ambiente) · [Evidências](evidencias/030-binder-system-server.tsv)

O [SyntheticPasswordCrypto](https://android.googlesource.com/platform/frameworks/base/+/android-15.0.0_r1/services/core/java/com/android/server/locksettings/SyntheticPasswordCrypto.java) importa uma chave para decifrar o protetor do usuário. Mesmo com SID zero o Android requer a chave na próxima abertura. A primeira tentativa pede proteção contra rollback. A segunda é responsabilidade do código upstream. O [serviço r1](https://android.googlesource.com/platform/system/security/+/android-15.0.0_r1/keystore2/src/service.rs) e a [política r1](https://android.googlesource.com/platform/system/sepolicy/+/android-15.0.0_r1/private/keystore2_key_contexts) são referências Apache 2.0.

- [x] Inspecionar o ELF da imagem fixada. Das 53 dependências transitivas, 35 estavam ausentes ou diferentes na projeção de b6594c6d. O inventário não cobre todos os perfis.
- [x] Observar no AVD a importação AES-256-GCM com finalidade exclusiva de decifrar, origem importada, nível SOFTWARE, recusa de cifrar e exclusão. A prova usa o domínio do shell. A política de LockSettings ainda exige prova própria.
- [x] Avaliar [Keychain](https://developer.apple.com/forums/thread/114456) e [Secure Enclave](https://developer.apple.com/documentation/security/protecting-keys-with-the-secure-enclave) no M3. A inclusão do marcador retornou -34018. Com [CryptoKit](https://developer.apple.com/documentation/cryptokit), outro processo abriu o registro e decifrou duas vezes. Outro proprietário, vínculo divergente, truncamento e duas mutações foram recusados. Copiar a representação opaca no mesmo Mac exige proteção adicional por isolamento do armazenamento.
- [x] Validar autorização do Binder e de locksettings_key, erros de política, metadados reais, substituição atômica, uso e remoção. Proibir troca de geração, vazamento do material e referências após revogação.
- [x] Demonstrar o caminho completo no SystemServer, interrupção durante gravação, reabertura e isolamento de dois ambientes descartáveis. Repetir M00 e comparar com a referência.

- [x] [Identidade por ambiente no M05](../docs/research/identidade-ambiente.md) · Separar abertura do protetor, autorização por chave e credencial do host. Provar falhas fechadas de autenticação, revogação concorrente e troca de proprietário. Não gerar SID ou HardwareAuthToken por equivalência presumida.

## Integração de 14 de dezembro

O perfil opcional `keystore` usa o mesmo supervisor e o mesmo domínio Binder dos demais participantes. A identidade keystore (UID 1017) publica o nome padrão com o fragmento VINTF v4 do AOSP e a interface de manutenção em outro nó. O avaliador da política da imagem verifica rebind, get_info, delete e change_user. O serviço valida PID, UID, SID, token e conteúdo. O transporte exige TF_CLEAR_BUF nos pedidos de importação e inicialização. O perfil recusa a primeira tentativa com -67 e deixa o cliente original decidir pela segunda. A operação geral permanece fora do perfil. O recorte de reabertura abaixo se limita ao ambiente de teste sem credencial.

O ambiente descartável de bc14464d chegou à confirmação do LockSettings para o usuário 0. Na sessão independente 6a30dd6b, os mesmos registros de proprietário, protetor e superchaves permaneceram idênticos e não houve nova importação. A validação do envelope na abertura e a ausência de reinicialização não provam que o cliente consegue destravar um usuário após uma interrupção. Faltam esse diferencial, revogação completa e prova de recuperação pelo Binder. Não aplicar ao armazenamento de uso pessoal.

## Reabertura do perfil sem credencial

O [ADR 055](../docs/decisions/decisoes.md) restringe o uso ao SystemServer do ambiente. A prova descartável usa vetor público AES-256-GCM, reabre o registro e verifica término direto ou após update, adulteração, limite agregado, liberação, geração, PID e tentativa de reutilização. A resposta de update permanece vazia. A resposta final exige autenticação e limpeza pelos dois saltos Binder. [Sessão integrada](030-inicializacao-sessao.md#fase-1000-e-usuário-0)

Em 7c94a870 o cliente original recebeu sucesso na consulta, criação, update e finish. O Android avançou até onBeforeUnlockUser. A interface separada IKeystoreAuthorization continuou indisponível e o provedor registrou aviso. A prova exclui credenciais, uso geral do Keystore e chaves de aplicativos dependentes de desbloqueio.

[Produto sem papel de parede](evidencias/130-wallpaper.md) · A declaração do serviço sem provedor mantinha o WMS à espera de desenho. Remover essa dependência no produto headless preservou os sete eventos nas aberturas observadas. A elegibilidade do APK ainda depende da transição legítima do usuário. Nenhuma inferência de acesso CE a partir do display.

## Interrupção da substituição em 15 dez.

O [teste do despacho de importação](../src/subsystems/android/keystore/import.rs) publica um protetor de teste. Um processo filho reabre o ambiente e despacha outra importação no nó de segurança. A compilação de teste interrompe o processo com código 42 após sync_all e antes de rename. A nova abertura encontrou um estágio, descartou-o, recuperou o identificador e data anteriores e aceitou uma substituição com outro identificador. Em 201855.YoASGggs passaram 316 testes com keystore, incluindo a interrupção. Clippy passou em 201907.2jLf3dGn.

O teste entra em Store::dispatch com um parcel de teste. A [reabertura pelo SystemServer](evidencias/030-sessao-protegida.md) usou outro ensaio. A campanha seguinte exercitou o cliente vivo e, em teste separado, a troca de proprietário durante a operação.
