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
- **YouTube Music:** busca, playlists e curtidas dentro do Lume. Leia o aviso mais abaixo.
- **Downloads:** usa o [yt-dlp](https://github.com/yt-dlp/yt-dlp) que você instalar. O Lume não vem com ele. Baixe só o que você tem direito de baixar.
- **7 idiomas:** português do Brasil e de Portugal, inglês, espanhol, francês, chinês e japonês. Muda em **Ajustes > Idioma**. As traduções ficam em `src/lang.tsv`, uma linha por texto; ainda sem revisão de nativos, então correções são bem-vindas.
- **Leve:** a tela é desenhada direto pelo Direct3D, sem navegador. O WebView2 só entra quando você usa o YouTube Music.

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

O Lume não tem servidor, conta própria nem coleta de uso. Biblioteca, ajustes e capas ficam em `%LOCALAPPDATA%\Lume\player`. Seus arquivos de música nunca são enviados.

| Recurso | Para onde vai | O que é enviado |
| --- | --- | --- |
| Letra no tempo | LRCLIB | artista, título e duração |
| Capas que faltam | MusicBrainz e Cover Art Archive | artista e álbum, ou título |
| Fotos dos artistas | YouTube Music, sem a sua conta | nome dos artistas |
| Perfil do Discord | o Discord aberto no seu PC | a música que está tocando |
| YouTube Music | Google | suas buscas e o que você toca de lá, como no site |

Todos vêm desligados. A lista também aparece em **Ajustes > Sobre**.

## Aviso sobre o YouTube Music

O Lume **não é um produto do Google nem do YouTube**, e não tem aprovação deles.

- Esta parte toca pelo player do YouTube fora da tela e usa endereços internos que o Google não documenta. **As regras do YouTube para aplicativos não permitem isso.** Pode parar de funcionar a qualquer momento e traz risco para a conta usada.
- Se você tem um canal ou uma conta importante, use sem conta ou com outra.
- O login acontece na página do próprio Google. O Lume não vê nem guarda a sua senha. A sessão fica só no seu PC e dá para apagar em **Ajustes > Conta**.
- Os anúncios não são bloqueados nem pulados.
- Quem não quiser essa parte pode deixar desligada. O resto funciona sem ela.

## Código de terceiros

A lista completa, com as licenças, está em [TERCEIROS.txt](TERCEIROS.txt). Para atualizar depois de mexer nas dependências:

```powershell
cargo run --example terceiros
```

## Licença

Copyright (C) 2026 Ryanm07

O Lume é software livre, sob a [GNU GPL, versão 3](LICENSE). Você pode usar, estudar, mudar e distribuir. Quem distribuir uma versão modificada precisa abrir o código dela com a mesma licença. Vem sem nenhuma garantia.
