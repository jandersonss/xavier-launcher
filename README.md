# Xavier Launcher (webOS)

Launcher nativo para TVs LG webOS com root/Homebrew Channel, escrito em **Rust** com **OpenGL ES 2.0**.
Não usa navegador: a interface inteira é desenhada na GPU, e só quando algo muda (parado, praticamente não consome CPU).

> A versão anterior, em HTML/CSS/JS, está preservada na tag `web-v1`.

![Tela inicial com acesso rápido e apps instalados](docs/screenshots/inicio.jpg)

| Personalização | Apps abertos |
| --- | --- |
| ![Janela de personalização](docs/screenshots/personalizacao.jpg) | ![Janela de apps abertos](docs/screenshots/apps-abertos.jpg) |

Imagens da TV simulada (`npm run dev`); na TV, os apps aparecem com os ícones originais.

## Recursos

- **Acesso Rápido**: até 6 atalhos, sugeridos automaticamente ou escolhidos na tela.
- **Apps instalados**: detectados via Luna Service, com os ícones originais. A última lista fica em cache e aparece no primeiro quadro.
- **Controles rápidos**: volume, mudo, brilho, desligar a tela (mantendo o áudio), trocar fundo e configurações.
- **Apps abertos**: abrir ou fechar para liberar memória.
- **Papéis de parede da internet**: quatro categorias, URL personalizada, troca automática e cache em disco.
- **Personalização por TV**: nome, subtítulo e cor de destaque.

| Controle | Teclado (desktop) | Ação |
| --- | --- | --- |
| Setas / OK / ponteiro | Setas / Enter / mouse | Navegar e ativar |
| Voltar | Esc | Fecha a janela ou mostra os apps abertos |
| Home | — | Volta ao launcher (veja [Botão Home](#botão-home)) |
| Vermelha | F1 | Mudo |
| Verde | F2 | Trocar fundo |
| Amarela | F3 | Recarregar apps e ícones |
| Azul | F4 | Personalizar |

## Build do `.ipk`

Requisitos: Linux x86_64, [rustup](https://rustup.rs), Node.js e o CLI do webOS (`ares-*`).

```bash
npm run build        # gera dist/com.usexavier.launcher_2.0.2_arm.ipk
```

Na primeira vez, `scripts/toolchain.sh` baixa para `.build/`, com SHA-256 fixado: Zig (linker/cross C),
cargo-zigbuild e o [SDL2 para webOS](https://github.com/webosbrew/SDL-webOS), que vai dentro do pacote.
A versão do Rust é fixada em `rust-toolchain.toml` porque as flags de FPU do alvo ARM ainda são instáveis no compilador.

Para lançar uma versão, troque o número em `appinfo.json`, `package.json`, `Cargo.toml` e neste
README.

## Instalar e abrir nas TVs

Os nomes das TVs são os cadastrados no CLI do webOS (`ares-setup-device --list` mostra quais são). Passe um ou
mais depois de `--`:

```bash
npm run tv:install -- <tv> [<tv>...]
npm run tv:launch -- <tv> [<tv>...]
```

Se uma TV falhar, as outras seguem e o comando termina listando as que falharam.

`tv:install` instala o `.ipk` da versão atual que já está em `dist/`; rode `npm run build` antes se
mudou o código. Se o `ares-install` falhar com `Unable to exec`, tente de novo: a falha costuma ser passageira.

O id do app é o mesmo da versão web, então a instalação a substitui. As preferências antigas ficavam no
`localStorage` do navegador e não são migradas: é preciso refazer nome, cor e atalhos uma vez.

Para voltar à versão web: `git checkout web-v1` e instale o `.ipk` que está em `dist/`.

## Desenvolver no computador

```bash
sudo apt install libsdl2-dev libgles2
npm run dev                  # TV simulada; XAVIER_DEMO=60 enche a grade para testar rolagem
npm test
```

| Variável | Efeito |
| --- | --- |
| `XAVIER_DEMO` | Simula a TV (o número define quantos apps) |
| `XAVIER_DATA_DIR` | Diretório de preferências e caches |
| `XAVIER_STATS` | Imprime o tempo de cada quadro no stderr |

## Código

| Arquivo | Papel |
| --- | --- |
| `main.rs` | Janela SDL2, contexto GLES2 e loop de eventos |
| `app.rs` | Estado, ações e animações |
| `view.rs` | Montagem das telas |
| `nav.rs` | Navegação espacial do controle remoto |
| `gfx.rs` | Renderizador: um shader e um atlas para toda a interface |
| `system.rs` | Threads que falam com a TV (apps, áudio, brilho, ícones) |
| `luna.rs` | Cliente do Luna Bus, com repetição como root via Homebrew Channel |
| `wallpaper.rs` | Catálogo, download, cache e decodificação dos fundos |
| `config.rs` | Preferências e diretório de dados |

## Botão Home

Quem decide o que o botão Home abre é a TV, não o launcher. Com o app **Home Chooser**
(`org.webosbrew.homechooser`) instalado, abra-o e escolha o Xavier Launcher. Ele guarda a escolha em
`/var/lib/webosbrew/homechooser/home`, que deve conter `com.usexavier.launcher`.

## Particularidades do webOS

Dois ajustes parecem dispensáveis no código, mas sem eles o launcher falha na TV (e só nela):

- **RPATH em vez de RUNPATH** (`scripts/rpath.mjs`): o webOS põe `/usr/lib` no `LD_LIBRARY_PATH`, que vence o
  RUNPATH. A TV carregaria o SDL2 da LG, cujos eventos de tecla têm outro formato, e o controle não funcionaria.
- **Espera de 100 ms em segundo plano** (`main.rs`): o SDL-webOS 2.30.12-webos.8 pede a janela de volta quando o
  Home é apertado, mas não envia o pedido enquanto o app dorme. Pode sair quando o pacote usar uma versão com a
  correção "wayland: flush webOS activation requests".

O volume é lido por `com.webos.audio/getVolume`, com `com.webos.service.apiadapter/audio/getStatus` como
alternativa, porque os métodos mudam entre versões do webOS.

### Diagnóstico

Pelo SSH da TV, como root:

```bash
P=$(pidof xavier-launcher)
grep -o '/[^ ]*libSDL2[^ ]*' /proc/$P/maps | sort -u      # deve ser o de com.usexavier.launcher/lib
grep com.usexavier.launcher /var/log/messages | tail      # aberturas e trocas de tela
```

Testado em webOS 4.10. O simulador do webOS só abre apps web e não serve para esta versão.

A fonte Inter é distribuída sob a SIL OFL (`assets/fonts/LICENSE-Inter.txt`).
