# Transações do SurfaceComposer

`surface-view-attach.parcel` é a transação que o `libgui` original do Android 15 r1 envia quando um `SurfaceView` aparece (AET-183). Foi capturada do Converter NOW, chamada `setTransactionState`, 2680 bytes, com os objetos Binder nas posições 120, 632, 732, 760, 1360, 1460, 1488, 2088 e 2608. Muda quatro camadas do app: o buffer BLAST, o contêiner, o fundo e os limites.
