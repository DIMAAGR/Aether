# AET-199 — Menu do Fossify Notes derruba o app em tela cheia

**Marco:** M07.5, no fim da campanha · **Estado:** Planejada · **Depende de:** AET-172, AET-187

## Relato

Do mantenedor, em 23/12/2026, com o app instalado, build 119 (0.15.0). Ele pediu para investigar no fim do M07.5.

1. Abrir o Fossify Notes e escrever numa nota.
2. Maximizar pelo botão verde da janela.
3. Clicar nos três pontinhos.

O app encerrou. Pilha do painel de erro:

```
java.lang.reflect.InvocationTargetException em main
  at java.lang.reflect.Method.invoke(Native Method)
  at FrameworkProbe.main(FrameworkProbe.java:177)
Caused by: java.lang.UnsupportedOperationException
  at android.os.Parcel.createExceptionOrNull(Parcel.java:3254)
  at android.os.Parcel.readException(Parcel.java:3151)
  at android.view.IWindowSession$Stub$Proxy.relayout(IWindowSession.java:1457)
  at android.view.ViewRootImpl.relayoutWindow(ViewRootImpl.java:9262)
  at android.view.ViewRootImpl.performTraversals(ViewRootImpl.java:3667)
```

O launcher não usa `-l`, então não há registro da sessão além desta pilha.

## O que se sabe

O Aether recusou um `relayout` com `EX_UNSUPPORTED_OPERATION`. O app não trata essa resposta e cai. Em `window_session.rs`, o `relayout` responde assim em cinco casos: mudança de política do diálogo, mudança do tipo da janela, janela escondida, limites do diálogo e superfície do diálogo maior que o teto de bytes.

**Hipótese, sem prova.** O menu recebe um tamanho ou posição que não cabe na janela depois de maximizada.

## Critérios de conclusão

- [ ] Reproduzir com `-l`, com e sem texto escrito, em tela cheia nativa e com a janela só ampliada.
- [ ] Causa identificada pelo texto da recusa, e o mesmo pedido comparado com o Android de referência.
- [ ] Correção pelo contrato do `relayout`, sem condição por app, com teste que falha antes.
- [ ] Menus dos outros apps do M07 abertos em tela cheia.
- [ ] Voltar da tela cheia com o menu aberto.
- [ ] Baseline da M00 preservada.

## Outra ocorrência, 24/12/2026

O VLC cai com a mesma exceção ao abrir uma atividade em formato de diálogo, provavelmente com `WRAP_CONTENT` e centralizada, porque `frame_extent` só aceita a janela inteira ou recortes no canto superior esquerdo. Os parâmetros da janela não foram registrados. Ocorrência na [AET-204](204-rede-dos-apps.md). Não prova que seja a causa do Notes.
