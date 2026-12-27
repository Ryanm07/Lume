# Lume

[English](README.en.md)

Player de música para Windows, feito em Rust. Toca o que está no seu PC, acompanha a letra e muda de cara por inteiro: cada tema tem o próprio layout, letra, efeitos e transições.

**Esta é uma versão beta.** Só foi testada no Windows 11 de 64 bits. Se algo quebrar, abra uma issue.

![Tela inicial](arte/fotos/inicio.png)

## O que ele faz

- **Suas músicas:** encontra os arquivos nas pastas que você escolher e organiza por música, álbum e artista. Lê MP3, FLAC, WAV, M4A, AAC, OGG, AIFF e MP4.
- **Som:** equalizador de 10 faixas, passagem suave entre músicas, taxa original do arquivo e escolha da saída.
- **Letras:** acompanham a música, em arquivo `.lrc`, na etiqueta da música ou pelo [LRCLIB](https://lrclib.net), se você deixar.
- **Mini player, timer para dormir e atalhos** que você mesmo define.
- **Outros players:** mostra e controla o que toca no Spotify e em outros programas, pelo próprio Windows.
- **Discord:** mostra no seu perfil a música que está tocando, se você ligar.
- **YouTube Music:** busca, playlists e curtidas dentro do Lume. Opcional, com ou sem conta.
- **Downloads:** usa o [yt-dlp](https://github.com/yt-dlp/yt-dlp) que você instalar. O Lume não vem com ele. Baixe só o que você tem direito de baixar.
- **7 idiomas:** português do Brasil e de Portugal, inglês, espanhol, francês, chinês e japonês. Muda em **Ajustes > Idioma**. As traduções ficam em `src/lang.tsv`, uma linha por texto; ainda sem revisão de nativos, então correções são bem-vindas.
- **Leve:** a tela é desenhada direto pelo Direct3D, sem navegador. O WebView2 só entra quando você usa o YouTube Music.

## Novidades da 1.4.0

![Galáxia](arte/fotos/galaxia.jpg)

- **Cada música vira um planeta.** Nas músicas do PC, relevo, clima e cores saem da análise do som. Nas do YouTube Music, saem do título, do artista, da duração e da cor da capa; o Lume não baixa o áudio.
- **O planeta muda com você.** Ele se desenvolve conforme você ouve. Depois de 7 dias sem tocar, começa a congelar aos poucos.
- **Galáxia.** Todas as músicas ficam em um mapa só. Arraste para mover, role para aproximar e clique duas vezes para tocar. Quando a música acaba, o Lume segue para as vizinhas.
- **Luz do centro.** Clique nela para ver o tempo ouvido, os planetas, os congelados e a mais ouvida, que ganha uma coroa.
- **YouTube Music na galáxia.** Entram as músicas tocadas, as curtidas e as das playlists e dos álbuns que você abrir. Esta parte é a menos testada; se algo não aparecer, abra uma issue.

## Novidades da 1.3.0

- **Playlists do PC.** Em **Playlists**, crie, renomeie e exclua listas com confirmação. Adicione arquivos pelo botão, arrastando para a lista ou clicando com o botão direito em uma música. Arraste a alça à esquerda de uma faixa para mudar a ordem. Use **Tocar** ou **Embaralhar**. Remover uma faixa preserva o arquivo.
- **M3U e M3U8.** Os caminhos relativos partem da pasta da lista. A exportação usa UTF-8 e grava caminhos relativos quando os arquivos estão na mesma unidade. O Lume também lê M3U antigo em Windows-1252. Faixas ausentes continuam na lista e voltam a ficar disponíveis quando o disco é reconectado. Abra a lista para conferir.
- **Ajustes > Som > Igualar volume.** Ligado por padrão para músicas do PC. O Lume lê ReplayGain e, quando falta, analisa uma faixa por vez em baixa prioridade. O resultado fica no perfil e passa a valer na próxima reprodução. A proteção de picos atua depois do equalizador e da mistura. Desligue para usar o áudio da 1.2.2.
- **Ajustes > Sobre.** O aviso automático de versões vem desligado. Ligado, consulta uma vez a cada 24 horas, incluindo betas. **Verificar agora** consulta na hora. O botão da versão abre a página de releases. O Lume não baixa nem instala atualizações.
- **Ajustes > Avançado.** **Continuar tocando ao fechar** mantém o Lume perto do relógio, com controles de reprodução, **Abrir** e **Sair**. Abrir o executável de novo restaura a janela. **Abrir com o Windows** vale só para o usuário atual e, com a opção anterior ligada, começa sem mostrar a janela. Se mover a pasta, abra o Lume no novo local para atualizar o caminho. As duas opções vêm desligadas.

## Temas

São 12 prontos: Brasa, Vitrola, Fita, Neon, Vidro, Revista, Bloco, Terminal, Cartaz, Hi-Fi, Polaroid e Espaço. No Polaroid dá para estourar as bolhas; no Espaço, clicar no céu solta um cometa.

![Telas da música](arte/fotos/temas.png)

![Outras telas](arte/fotos/telas.png)

Em **Ajustes > Aparência** dá para mudar tudo: cores, lugar do menu e da barra, jeito do Início e das listas, tela da música, medidor de som, fundo (até com uma imagem sua), efeitos, transições, letras e formas. Depois é só salvar com o seu nome, ou exportar para um arquivo e mandar para alguém.

![Editor de temas](arte/fotos/ajustes.png)

As músicas, os artistas e as capas das fotos são inventados.

## Instalar

1. Baixe o `.zip` na página de [versões](https://github.com/Ryanm07/Lume/releases) e extraia. As licenças vêm junto.
2. Abra o `Lume.exe`. Não tem instalador.

O programa não é assinado, então o Windows pode mostrar um aviso na primeira vez. Se preferir, compile você mesmo com os passos abaixo.

Feito e testado no Windows 11 de 64 bits.

## Compilar

Precisa do [Rust](https://rustup.rs) e das ferramentas de C++ da Microsoft, que o instalador do Rust oferece.

```powershell
cargo run --release
```

Para gerar o programa de distribuição, sem caminhos do seu PC dentro dele:

```powershell
powershell -ExecutionPolicy Bypass -File compilar.ps1
```

Testes:

```powershell
cargo test --lib
```

## Privacidade

O Lume não tem servidor, conta própria nem coleta de uso. Biblioteca, ajustes, capas, playlists, medições de volume, planetas e histórico de escuta ficam em `%LOCALAPPDATA%\Lume\player`. Seus arquivos de música nunca são enviados.

| Recurso | Para onde vai | O que é enviado |
| --- | --- | --- |
| Letra no tempo | LRCLIB | artista, título e duração |
| Capas que faltam | MusicBrainz e Cover Art Archive | artista e álbum, ou título |
| Fotos dos artistas | YouTube Music, sem a sua conta | nome dos artistas |
| Verificação de versões | GitHub Releases | pedido da lista de versões públicas do Lume, sem dados da biblioteca nem da conta |
| Perfil do Discord | o Discord aberto no seu PC | a música que está tocando |
| YouTube Music | Google | suas buscas e o que você toca de lá, como no site |

As consultas automáticas vêm desligadas. A lista também aparece em **Ajustes > Sobre**. Playlists e análise de volume funcionam localmente. A inicialização usa o valor `Lume.Player` em `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`, removido ao desligar a opção.

## Sobre o YouTube Music

O Lume é um cliente não oficial, sem ligação com o Google ou o YouTube. Mudanças no site podem afetar esta parte, e o uso com a sua conta é por sua conta e risco.

- Dá para usar com ou sem conta.
- O login acontece na página do próprio Google. O Lume não vê nem guarda a sua senha. A sessão fica só no seu PC e dá para apagar em **Ajustes > Conta**.
- Os anúncios não são bloqueados nem pulados.
- Esta parte é opcional. O resto funciona sem ela.

## Código de terceiros

A lista completa, com as licenças, está em [TERCEIROS.txt](TERCEIROS.txt). Para atualizar depois de mexer nas dependências:

```powershell
cargo run --example terceiros
```

## Licença

Copyright (C) 2026 Ryanm07

O Lume é software livre, sob a [GNU GPL, versão 3](LICENSE). Você pode usar, estudar, mudar e distribuir. Quem distribuir uma versão modificada precisa abrir o código dela com a mesma licença. Vem sem nenhuma garantia.
