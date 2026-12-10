## Novidades do 0.2.0

- **Popup compacto**, o novo padrão: um cartão pequeno com capa, música e controles que ocupa pouco da tela. O popup grande, com o disco, continua disponível.
- **Painel de volume com mixer** (opcional): aparece no lugar do volume do Windows e abre o volume de cada app. Em tela cheia, as teclas continuam com o Windows.
- **Volume da vitrola muda só o app de música**: o resto do computador fica como está. Dá para voltar ao volume geral nas configurações.
- **Widget na barra de tarefas**: capa, nome da música e artista, barrinhas do som, botões de controle, clique para abrir o popup, roda do mouse para o volume, linha de progresso, escolha do monitor e prévia ao vivo.
- **Aviso de Caps, Num e Scroll Lock** (opcional), discreto, na parte de baixo da tela.
- **Janela de configurações** própria, com seções, desenhos e ícones em cada opção e navegação pelo teclado.
- **Fonte de mídia**: escolha tocar de todos os apps, só Spotify ou só YouTube Music, e ignore apps específicos.
- **Painel em janela larga e baixa** ganhou um layout próprio (disco inteiro, texto e letra lado a lado).
- Aleatório e repetir, linha de duração com pulo, opção de não aparecer sobre tela cheia e de esconder o ícone da bandeja.
- Mais leve: o navegador embutido encolhe a memória quando o painel está escondido, e a política de segurança de conteúdo ficou estrita.
- Acessibilidade: movimento reduzido, modo de alto contraste e contraste mínimo 3:1 nos controles.

O painel de volume e o aviso de teclas vêm desligados. Quando ligados, o app observa no teclado só as teclas de volume e Caps/Num/Scroll Lock.

## Instalar

1. Baixe **`Vitrolinha_*_x64-setup.exe`** abaixo e abra. Instala só para o seu usuário (não pede administrador), cria o atalho no menu Iniciar e traz um desinstalador.
2. Prefere sem instalar? Use o `.zip` portátil.

Requisitos: Windows 10 ou 11 de 64 bits com o WebView2 (já vem no Windows 11; o instalador baixa se faltar). Feito e testado no Windows 11; o Windows 10 deve funcionar, mas ainda não foi testado.

### O Windows mostrou "O Windows protegeu o computador"?

O instalador ainda **não é assinado digitalmente**, então o SmartScreen avisa sobre apps novos. Clique em **Mais informações → Executar assim mesmo**. Para conferir que o arquivo é o mesmo que o GitHub compilou, compare o hash:

```powershell
(Get-FileHash .\Vitrolinha_*_x64-setup.exe).Hash
```

com o de `SHA256SUMS.txt`. O código e o processo de compilação estão neste repositório (`.github/workflows/build.yml`).

---

