# Luma Music 演示素材

六首示范曲使用 [Mutopia Project](https://www.mutopiaproject.org/) 曲目页标记为 Public Domain 的 MIDI 排谱。下表列出历史底本和数字排谱维护者。程序通过 `piano.rs` 读取音高、时值、力度和速度，用加法合成实时演奏，没有使用演奏录音、采样包或外部音源。

| 文件 | 曲谱与版本 | 排谱维护者 |
|---|---|---|
| 931.mid | 贝多芬[《致爱丽丝》WoO 59](https://www.mutopiaproject.org/cgibin/piece-info.cgi?id=931&lang=en)，Breitkopf & Härtel，1888 | Stelios Samelis |
| 504.mid | 舒曼[《梦幻曲》Op. 15 No. 7](https://www.mutopiaproject.org/cgibin/piece-info.cgi?id=504)，Leichte Stucke，1900 | Ying-Chun Liu |
| 468.mid | 肖邦[《E 小调前奏曲》Op. 28 No. 4](https://www.mutopiaproject.org/cgibin/piece-info.cgi?id=468)，Peters，1879 | Magnus Lewis-Smith |
| 2206.mid | 巴赫[《C 大调前奏曲》BWV 846](https://www.mutopiaproject.org/cgibin/piece-info.cgi?id=2206)，1722 年柏林手稿 D B Mus. ms. Bach P 202，采用双吉他转写的音符，以合成钢琴音色演奏 | Jeffrey Olson |
| 1777.mid | 德彪西[《第一号阿拉伯风格曲》](https://www.mutopiaproject.org/cgibin/piece-info.cgi?id=1777)，Durand et Fils，1904 | Keith O'Hara |
| 23.mid | 乔普林[《枫叶拉格》](https://www.mutopiaproject.org/cgibin/piece-info.cgi?id=23)，1899 年初版的复刻本 | Chris Sawer |

[封面图集](covers.png)由内置 image_gen 工具生成，使用[这份提示词](cover-prompt.txt)。播放器从同一张图集取样，导入的文件也依次使用这六张插画。
