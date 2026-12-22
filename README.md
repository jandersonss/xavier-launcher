# Xavier Launcher (webOS)

Launcher leve e responsivo em HTML/CSS/JS puro (zero frameworks) para TVs LG webOS com root/Homebrew Channel, com suporte a perfis por TV (`tv-sala` e `tv-2`), detecção automática de apps via Luna Service, controles rápidos de áudio/brilho e papéis de parede da internet.

## Recursos

- **Perfis `tv-sala` e `tv-2`**: Tema, cor de destaque, categoria de fundo e atalhos salvos localmente por TV (alterne pelo botão no topo ou tecla **Amarela** do controle).
- **Acesso Rápido**: YouTube AdFree, IPTV, Kodi, Moonlight, HDMI 1, TV ao Vivo e Homebrew Channel (com fallback automático de `appId`).
- **Apps Instalados**: Detectados automaticamente via `luna://com.webos.applicationManager/listLaunchPoints`.
- **Controles Rápidos**: Volume (`+`, `-`, `Mudo`), Brilho (`backlight`), Desligar Tela (mantendo áudio), Trocar Fundo e Configurações.
- **Papéis de Parede da Internet**: Categorias *Natureza*, *Espaço*, *Arquitetura* e *Minimalista*, além de suporte a URL personalizada e fallback offline.
- **Navegação 100% Controle Remoto**: Setas direcionais, `OK/Enter`, `Voltar`, além das teclas coloridas (Vermelho: Mudo, Verde: Trocar Fundo, Amarelo: Alternar TV, Azul: Configurações).

## Build do `.ipk`

Dentro da pasta `~/Desenvolvimento/Javascript/xavier-launcher`:

```bash
npm run build
```

Isso gera `./dist/com.usexavier.launcher_1.0.0_all.ipk` (ou use `npm run build:min` para minificar com o `ares-package`).

## Instalar e abrir nas TVs (`tv-sala` e `tv-2`)

```bash
# Instalar em cada TV
npm run install:tv-sala
npm run install:tv-2

# Ou gerar o build e instalar nas duas de uma vez
npm run install:all

# Abrir o launcher na TV
npm run launch:tv-sala
npm run launch:tv-2
```

## Definir como Launcher padrão (Opcional - webOS com root)

No Homebrew Channel ou via SSH na TV, você pode usar o **webos-autostart** / script de boot para iniciar `com.usexavier.launcher` ou remapear o botão Home via `keyd` / `webosbrew` para apontar para `com.usexavier.launcher`.
