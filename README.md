# Xavier Launcher (webOS)

Launcher nativo para TVs LG webOS com root/Homebrew Channel, escrito em **Rust** com **OpenGL ES 2.0**.
Não usa navegador: a interface inteira é desenhada na GPU, e só quando algo muda (parado, não consome CPU).

> A versão anterior, em HTML/CSS/JS, está preservada na tag `web-v1`.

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
| Vermelha | F1 | Mudo |
| Verde | F2 | Trocar fundo |
| Amarela | F3 | Recarregar apps e ícones |
| Azul | F4 | Personalizar |

## Build do `.ipk`

Requisitos: Linux x86_64, [rustup](https://rustup.rs) e o CLI do webOS (`ares-*`).

```bash
npm run build        # gera dist/com.usexavier.launcher_2.0.2_arm.ipk
```

Na primeira vez, `scripts/toolchain.sh` baixa para `.build/`, com SHA-256 fixado: Zig (linker/cross C),
cargo-zigbuild e o [SDL2 para webOS](https://github.com/webosbrew/SDL-webOS), que vai dentro do pacote.
A versão do Rust é fixada em `rust-toolchain.toml` porque as flags de FPU do alvo ARM ainda são instáveis no compilador.

## Instalar e abrir nas TVs

```bash
npm run install:tv-sala      # ou install:tv-2, ou install:all (compila e instala nas duas)
npm run launch:tv-sala       # ou launch:tv-2
```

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

## Definir como launcher padrão (opcional)

No Homebrew Channel ou via SSH, use um script de boot do webosbrew para abrir `com.usexavier.launcher`,
ou remapeie o botão Home para ele.

A fonte Inter é distribuída sob a SIL OFL (`assets/fonts/LICENSE-Inter.txt`).
