# OpenDitando

Ditado offline para o Omarchy: um balão pequeno mostra a voz e as palavras enquanto você fala, e o
texto entra onde o cursor está.

- `engine/`: o motor de reconhecimento de voz em Rust. Usa o [TinyASR](https://github.com/dkaraush/tinyasr) (Apache-2.0,
  cópia em `engine/vendor/tinyasr`), roda só no processador e só existe enquanto você dita.
- `app-rune/`: o aplicativo desktop nativo (`openditando`) em **Rust + Rune** (Vulkan/Wayland), com histórico,
  heatmap responsivo, palavras, modelos, seletor de idioma (`Sistema` / `Português (Brasil)` / `English`, padrão
  de fábrica `en` fora de `pt-BR`), controles de janela opcionais (CSD `— □ ×`) e configurações.
- `plugin/`: o balão, o ícone da barra e o painel rápido para o Omarchy (Quickshell/QML, sem symlinks).
- `shared/`: assets compartilhados (`i18n/`, `fonts/` e `desktop/`).
- `packaging/`: pacote Arch/Omarchy (`PKGBUILD`), instalador do plugin e scripts `.deb`/`.AppImage`.
- `./install.sh` compila e instala o motor + app Rune + plugin do Omarchy (`./install.sh remove` remove).
- `./try.sh` abre só o balão, sem instalar.

No balão: a vassoura apaga a última frase (cada pausa fecha uma) e, segurando 1 segundo, apaga todas; a
gravação continua. O X e o Esc descartam tudo e fecham. O botão laranja, o Enter e o
atalho param e escrevem.

Comandos: `omarchy-shell ditando toggle`, `stop`, `erase`, `eraseAll`, `cancel`, `state`, `window`, ou `openditando [home|words|models|languages|settings]`.

## Usar outro modelo

O TinyASR, do Telegram, vem de fábrica e já basta para começar. Para somar outro: abra o OpenDitando
na página **Modelos** (ou painel > Modelo). Cada modelo vira um arquivo JSON em
`~/.config/ditando/models/`, que pode ser copiado para outra pessoa (tire a `key` antes).

### Pedir para o Seu Agente

Se você usa um agente de código neste computador, ele pode configurar e testar um modelo para você: abra **Modelos > Copiar Pedido para o Agente** e cole no chat, ou peça para o agente rodar `ditando guide`. Assim que ele adicionar o arquivo em `~/.config/ditando/models/`, o OpenDitando já mostra o modelo sem precisar reabrir a janela.

### Descobrir o que já existe neste computador

`ditando find-models` lista em JSON o que já está disponível, sem rodar nada pesado:

- servidores locais nas portas comuns com formato OpenAI (`/v1/audio/transcriptions`), como
  Speaches (`8000`), LocalAI (`8080`), `whisper-server` (`8080`/`8081`) e `whisper-asr-webservice` (`9000`);
- programas no `PATH` que transcrevem (`whisper-cli`, `whisper-cpp`, `transcribe-cli`, `handy-transcribe`);
- arquivos de modelo (`.gguf` e `.bin` do whisper.cpp) nas pastas comuns e no cache do Hugging Face.

Cada item já vem com a receita pronta em `recipe`, que pode ser passada direto para `ditando add-model`.

### Formato da receita

Uma receita é um JSON com `name` e um destes modos:

1. **Arquivo de modelo local** (`.gguf` ou `.bin` do whisper.cpp; roda no auxiliar separado `ditando-model`, só quando escolhido):

```json
{ "name": "Whisper Tiny", "file": "~/models/whisper-tiny-Q4_K_M.gguf" }
```

2. **Link HTTPS de modelo no Hugging Face** (baixa só o arquivo `.gguf` ou `.bin`, nunca executa nada; links `/blob/` viram `/resolve/`):

```json
{ "name": "Whisper Tiny", "url": "https://huggingface.co/handy-computer/whisper-tiny-gguf/resolve/main/whisper-tiny-Q4_K_M.gguf" }
```

3. **Programa local** que recebe a gravação (WAV, 16 kHz, mono) em `{audio}`, o idioma em `{language}`, e escreve o texto na saída:

```json
{ "name": "Whisper", "run": "whisper-cli -m ~/ggml-base.bin -f {audio} -l {language} -nt -np" }
```

4. **Servidor no padrão `/v1/audio/transcriptions` da OpenAI** (`model` e `key` são opcionais; se `run` já tiver caminho, como `/inference`, ele é mantido):

```json
{ "name": "Meu servidor", "run": "http://localhost:8000", "model": "whisper-1", "key": "" }
```

Para adicionar pela linha de comando: `ditando add-model < receita.json` (e `ditando models` / `ditando remove-model ID`).

- O modelo escolhido escreve o texto final. O texto ao vivo continua sendo do TinyASR.
- Se o arquivo não puder ser lido, o programa faltar ou o servidor estiver desligado, o TinyASR escreve a frase e o balão avisa o motivo.
- Fora deste computador, a voz vai pela internet, e o painel mostra isso.

## Minhas palavras

Nomes e termos que o modelo escreve errado ficam em `~/.config/ditando/words.json`, ou na página **Palavras** da janela:

```json
[{ "word": "Nasdaq" }, { "word": "Fair Value Gap", "heard": ["fair velho garp"] }]
```

O que soa quase igual a `word` é corrigido sozinho; `heard` é para o que fica longe demais. Vale para
qualquer modelo e também no texto ao vivo.
