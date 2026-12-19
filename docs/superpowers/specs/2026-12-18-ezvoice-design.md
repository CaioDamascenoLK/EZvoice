# EZvoice: documento de projeto

*Data: 18/12/2026*

## 1. O que é e por quê

EZvoice é um app de PC pro Windows, da família EZ do Caio (EZhost, EZmysql, EZguard...), que funciona como um "estúdio de voz":

1. **Melhora a captação**: tira ruído, chiado e eco do quarto, deixa a voz encorpada e com volume constante.
2. **Troca a voz** de um jeito que soe **o mais natural possível**, inclusive de voz masculina pra feminina.

Tem que funcionar **ao vivo** (live no TikTok LIVE Studio/OBS, Discord, jogos) e em **áudio gravado**.

Motivação principal: dar voz às lives de VTuber do Caio, com uma voz que combine com o avatar, sem soar como "efeito de voice changer".

## 2. Metas, não-metas e anti-metas

**Metas**
- Voz convertida que soe natural, mantendo entonação e emoção do Caio.
- Modo Live com atraso baixo o bastante pra live e call (alvo: até ~60 ms no total).
- Rodar no PC do Caio: **GTX 1650 (4 GB) + 16 GB de RAM**, jogando jogo pesado ao mesmo tempo no modo Live.
- Ser usável por leigo: ligar, escolher a voz, selecionar o microfone do EZvoice no outro programa, pronto.

**Não-metas (v1)**
- Versão pra Mac/Linux ou celular.
- Plugin VST.
- Clonar voz a partir de poucos segundos de áudio (zero-shot).

**Anti-metas (seria fracasso mesmo funcionando)**
- O modo Live roubar a placa de vídeo do jogo ou fazer o jogo travar.
- Voz com cara de robô/esquilo quando o objetivo é natural.
- Atraso perceptível entre a boca do avatar e a voz.
- Ajudar a imitar uma pessoa real sem consentimento.

## 3. Restrições

- **Hardware alvo:** GTX 1650 sem núcleos de IA dedicados, 4 GB de VRAM. IA pesada em tempo real nela fica com 200 a 400 ms de atraso e disputa a placa com o jogo.
- **CPU também é disputada** quando ele joga coisa pesada (ex.: Cyberpunk 2077). O modo Live tem que ser leve em CPU também.
- **SSD do Caio sem espaço pra compilar:** builds e releases saem pelo **GitHub Actions**, com o instalador de Windows anexado na release, automático.
- **Microfone virtual no Windows** exige driver de áudio. Escrever e assinar driver próprio está fora do escopo da v1.
- **VB-Cable** é donationware; embutir no instalador exige seguir os termos de distribuição da VB-Audio (seção 3.4 dos termos gerais). Não pode simplesmente ir junto.

## 4. Abordagens consideradas

| # | Abordagem | Prós | Contras |
|---|-----------|------|---------|
| 1 | Só efeitos clássicos (tom + formante) + limpeza leve | Levíssimo, atraso ~0, roda junto com qualquer jogo | Voz feminina nunca fica natural |
| 2 | IA pesada na GPU (tipo RVC) pra tudo | Voz mais natural possível | Na 1650: 200 a 400 ms ao vivo e briga com o jogo |
| **3** | **Dois modos: Live com IA leve na CPU, Gravação com IA pesada na GPU** | Live leve e rápido; gravação com qualidade máxima | Duas famílias de modelo pra manter; voz "live" um pouco menos fiel que a "gravação" |

**Escolhida: 3**, pelo Caio. Junta o melhor de cada uma: a live não trava o jogo e o material gravado sai com a melhor voz que o PC dele consegue.

## 5. Como o usuário vai usar

### Tela principal / Modo Live
- Escolhe o **microfone de entrada**.
- Botão grande **Liga/Desliga**.
- **Cadeia de som**, cada etapa liga/desliga separada:
  1. **Limpeza** (ruído, chiado, eco)
  2. **Conversão de voz** (modelo leve na CPU)
  3. **Acabamento** (equalização, compressor, ganho)
  Dá pra usar só a limpeza com a voz normal.
- **Retorno no fone** opcional (pra se ouvir).
- **Atalhos de teclado** globais pra trocar de voz e ligar/desligar no meio da live.
- Indicadores na tela: **atraso atual** e **uso de CPU** do EZvoice.
- Nos outros programas, o usuário seleciona o microfone virtual do EZvoice.

### Modo Gravação
- Arrasta um arquivo de áudio ou grava direto no app.
- Escolhe voz e qualidade; processa na **GPU** com o modelo pesado (sem pressa, qualidade máxima).
- Ouve **antes/depois** e exporta **WAV/MP3**.
- Limpeza e acabamento também disponíveis aqui (dá pra só tratar um áudio sem trocar a voz).

### Vozes
- **Biblioteca em cards.** Cada voz tem duas versões: **"live"** (leve) e **"gravação"** (pesada). Se só existir uma, o card mostra em qual modo ela funciona.
- **Ajuste fino por voz:** tom, formante ("tamanho da garganta"), quanto da voz original vaza.
- Vem com **algumas vozes prontas de licença livre** (pelo menos: feminina, masculina grave e algumas estilizadas).
- **Aba "Treinar voz":** o usuário fornece gravações de alguém que cedeu a voz (ou dele mesmo) e o app treina as duas versões na GPU. Pode levar horas; tem que poder pausar/continuar e mostrar progresso.
- **Importar modelos** baixados de fora, com aviso pedindo pra conferir a licença.
- Treino e importação mostram um aviso curto: só usar vozes de quem consentiu.

## 6. Decisões de como construir (chamadas da Íris, o Caio pode corrigir)

- **Linguagem:** Rust no núcleo (áudio em tempo real + inferência).
- **Interface:** Tauri com front em **HTML/CSS/JS puro**, sem framework (preferência do Caio; mesmo esquema do EZguard).
- **Inferência:** ONNX Runtime (ou tract), CPU pro Live, CUDA/DirectML na GPU pra Gravação e Treino.
- **Limpeza:** DeepFilterNet 3 (MIT, tem runtime oficial de tempo real em Rust, roda a 48 kHz na CPU). Alternativa mais leve de reserva: RNNoise (nnnoiseless, Rust puro).
- **Conversão Live:** modelo leve de CPU. Candidatos: Beatrice 2 (feito pra CPU, uma thread, baixa latência) e LLVC (menos de 20 ms em CPU, open source, um modelo por voz-alvo). **Escolher pelo que tiver licença compatível com distribuição** (a edição JVS do Beatrice, por exemplo, não é MIT).
- **Conversão Gravação:** RVC (ou equivalente de qualidade) exportado pra ONNX, rodando na GPU.
- **Treino:** pipeline de treino empacotado (provavelmente Python embutido) chamado pelo app; é a parte mais pesada de empacotar.
- **Microfone virtual (v1):** o app detecta se há um cabo virtual instalado (VB-Cable ou similar); se não houver, guia a instalação com um botão. Driver próprio fica pra depois.
- **Áudio:** cpal/WASAPI em modo de baixa latência, buffers curtos.
- **Releases:** GitHub Actions compila e publica a release com instalador de Windows, automático a cada versão.
- **Repo:** `EZvoice` no GitHub (o Caio cria, como nos outros projetos).

## 7. O que fica com quem for construir

- Escolha final dos modelos de conversão, depois de checar licença, qualidade de voz masculina→feminina e uso de CPU no hardware alvo.
- Quais vozes prontas vão no instalador (só licença livre e redistribuível).
- Tamanho de buffer, taxa de amostragem interna e crossfade entre blocos.
- Layout visual (seguir a identidade EZ, mas caprichado como o EZguard).
- Como empacotar o treino sem deixar o instalador gigante (download sob demanda é aceitável).

## 8. Riscos

- **CPU disputada com jogo pesado:** se o modelo leve ainda pesar, oferecer um "modo econômico" (só limpeza + efeito clássico).
- **Licença dos modelos e vozes:** bloqueador real; checar antes de escrever código.
- **Treino na 1650:** 4 GB de VRAM limita o tamanho do lote; pode ser lento.
