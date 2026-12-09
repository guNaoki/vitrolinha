## Novidades do 0.2.0

- **Janela de configurações** própria, com seções (Reprodução, Disco e som, Visual e conteúdo, Janelas, Integrações, Geral), desenhos e ícones em cada opção e navegação pelo teclado.
- **Widget na barra de tarefas** configurável: capa, nome da música e artista, barrinhas do som, largura do texto, rolagem do que não cabe e posição, com prévia ao vivo.
- **Painel em janela larga e baixa** ganhou um layout próprio (disco inteiro, texto e letra lado a lado).
- **Fonte de mídia**: escolha tocar de todos os apps, só Spotify ou só YouTube Music, e ignore apps específicos.
- Popup menor e mais legível, avisos de teclas Caps/Num Lock, aleatório e repetir, linha de duração com pulo e volume na barra de cima.
- Mais leve: o navegador embutido encolhe a memória quando o painel está escondido, e a política de segurança de conteúdo ficou estrita.
- Acessibilidade: movimento reduzido, modo de alto contraste e contraste mínimo 3:1 nos controles.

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

