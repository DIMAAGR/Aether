# G7 · Contratos de permissões por consumidor

## G7.5a · Interesse no AppOps

20/12/2026, etapa C. O SystemServiceRegistry r1, linhas 861–868, usa getServiceOrThrow e cria AppOpsManager se houver Binder. IAppOpsService.aidl 47–50, 137, 153–159 distingue consulta, anotação e operações com dispositivo. Uma consulta ao manager é insuficiente para selecionar o modo ou a política de uma operação.

Reanálise local 220646.rDuD6GmB, via evidence-run. Considerou sessões preservadas com contador Binder completo (binder_count.read e binder-count-end), com remetentes Counter e Calculator e evidência de oferta, consulta ou ausência de appops. Dez sessões QuickCore mostraram 20 consultas sem objeto. Seis SystemServer publicaram o serviço. Nenhuma das dezesseis registrou despacho dos aplicativos para com.android.internal.app.IAppOpsService. A ausência de registro de interesse é compatível com versões anteriores do instrumento que omitiram o nome. A amostra não prova que todos os outros aplicativos dispensem AppOps.

A partir desta revisão, FirstUse reconhece exclusivamente o nome literal appops nos códigos 1 e 2 do IServiceManager. Isso identifica consulta por papel e PID, antes de eventual publicação. Continuam faltando os contratos concretos de G7.5. Não oferecer um nó, atribuir modos padrão, iniciar AppOps nem conceder URI com base apenas nessa análise. As próximas referências dos apps do catálogo devem distinguir a operação completa, usuário, pacote, UID, atribuição e dispositivo. Para pedidos de permissões em tempo de execução, manter G7.6 e a decisão sobre PermissionController em aberto.

Rustfmt 220851.rMYyacXA. Teste local de FirstUse aprovado no lote 221533.ukc8EPIx, 795 unitários e 25 ignorados; Clippy 221645.d36MBfuD e 221656.6BtQlAHE nos dois perfis. Coleta gráfica G12.4bg no host em 220851.3erqx4og saiu 3 por falta de ociosidade; nenhum caso foi executado.
