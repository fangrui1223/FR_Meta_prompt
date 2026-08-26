# CHANGELOG

本文件记录 `MP-ECOM-TOPS-001` 的版本变化。中文 `zh-CN` 为内容母版，英文 `en-US` 与其保持语义等价。

## [5.0.0] — 2026-08-26

### 状态

- Lifecycle: `draft`
- Initial evaluation evidence: `untested`
- Parent version: `4.0.0`

### Evaluation basis

- 用户对`MP-ECOM-TOPS-001@4.0.0#en-US`首批九图总体满意，但发现生成结果中超过一半为全身图；根因是半身动作允许补齐下肢，并且`03/06/09`被预先固定为全身机位。
- 用户确认全身图应跟随姿态参考的天然景别分布，不再为了“每套一张全身”强行补腿；整批可在2—4张全身图之间浮动，通常为2—3张。
- 姿态参考目录在原28张基础上新增5张原生全身参考；重新核对后形成33项可执行动作卡，其中H原生半身13项、T原生七分／膝上11项、F原生全身9项。
- 用户希望长裤搭配增加阔腿、拖地和宽松版型，但确认这些只能作为穿搭候选，不应成为固定配额或反向控制景别。

### Changed

- 将主动作池由28项扩展为33项，并为每张动作卡明确H、T或F原生景别；新增P29—P33五项原生全身动作卡，继续绑定姿态、手势、承重、头部、视线、表情和头发状态。
- 禁止从H或T参考推断、补齐或发明不可见的膝部、双腿与鞋履；身材比例锁只约束当前画面中可见的人体比例，不构成扩大取景范围的许可。
- 取消`03/06/09`固定全身：`01/04/07`保护为H或T商品主展示，`02`保持唯一标准背面半身图，`03/05/06/08/09`根据所选动作卡的原生景别自适配。
- 整批使用2—4张F原生全身图，通常为2—3张；取消每套搭配必须包含一张全身图的要求。
- 建立包含全部33项动作卡的景别均衡主序列，并继续使用`V01—V28`确定性起点表；任意有效八卡窗口均包含2—3项F原生全身动作，避免全身图过量或完全缺失。
- 继续保留三套搭配各三张、组内完整穿搭和主题空间锁、唯一背面机位、A组六种白色工作室轮换、B组固定背景与光源母版、C组八种海岸子空间轮换。
- 将年轻感阔腿裤、拖地裤和宽松长裤加入下装候选池，但不设出现配额，不用下装反向决定镜头景别，并排除成熟正式西装语境。

### Compatibility

- Major output-contract change: shot framing is now resolved from native action-card framing instead of the fixed six-half-body/three-full-body layout.
- Input remains two shared references plus one required `BATCH_VARIATION_CODE: V01` through `V28`, and output remains nine standalone vertical `3:4` prompts grouped into three locked looks.
- Output headings now describe product-display or native-framing supplementary shots rather than preassigning `03/06/09` as full-body shots.
- Current version is an untested draft and is neither released nor recommended.

## [4.0.0] — 2026-08-25

### 状态

- Lifecycle: `draft`
- Initial evaluation evidence: `untested`
- Parent version: `3.0.0`

### Evaluation basis

- 用户以`MP-ECOM-TOPS-001@3.0.0#en-US`连续运行四批，确认C组海岸背景高度相似，且海岸穿搭反复收敛为白色内搭加蓝色牛仔裤。
- 四批中01反复撩头发、03反复向前走、09反复奔跑，说明3.0.0的机位措辞、分场景动作库、全局风感和固定表情共同形成强语义吸引，普通“随机选择”无法提供跨批次变化。
- 用户确认模特体态需要更自信优雅，但要求仅使用正向体态描述；B组背景和光源同时以指定暖灰灰泥墙、大尺度柔边枝叶影参考为固定母版。
- 用户提供28张互不重复的姿态参考，并确认动作卡同时复刻姿态、表情、视线和头发状态；道具可按穿搭替换，半身参考用于全身机位时可补全协调下肢。

### Changed

- 新增必填`BATCH_VARIATION_CODE: V01`至`V28`，以确定性起点表驱动动作轮换、A组工作室光影、C组海岸子空间和穿搭矩阵；缺失或无效代码时停止，不回退伪随机。
- 将原10项常规、5项墙面和6项互动动作库替换为一个带兼容标签的28项全局高保真动作池，另为02保留4项代码轮换的标准背面动作。
- 每张主动作卡完整描述身体朝向、手臂和双手关系、承重、头部、视线、表情与头发状态；同批八个普通机位不重复，同机位相邻代码不重复，镜像凑数关闭。
- 取消每组强制撩发、九张全局风感、4/3/2固定表情配额，以及03走路、08撩发、09行走/转身/小跑等机位级动作诱导；表情与头发改为随动作卡绑定。
- 固定长腿身材锁加入“70%挺拔时装体态＋30%生活化松弛”的纯正向体态基线；参考姿势仅做轻微颈肩与纵向线条优化。
- 取消A短裙、B短裤、C长裤的场景固定绑定，改为由下装轮廓、材质颜色、上衣穿法、内搭、鞋履和包配组成的代码偏移矩阵；每批三套保持三种不同轮廓，限制纯白内搭和蓝色牛仔长裤各自最多一套。
- A组增加六种代码轮换的白色工作室方案，包含无窗格、无叶影、无投影图案的纯净白色柔光方案。
- B组固定为暖灰浅色手工灰泥墙、连续抹刀纹、大尺度柔边枝叶投影、左上前侧宽幅自然光和中低反差，并保持相机光轴垂直墙面。
- C组扩展为沙滩、礁石、悬崖、海港/栈桥、沙丘草径、木栈道、沿海公路和海边小镇八种代码轮换子空间；同组三张仍保持同一地点、天气和光线。

### Compatibility

- Major input-contract change: callers must add one valid batch variation code even though the two shared image references remain unchanged.
- Output remains nine standalone vertical `3:4` prompts with shots `01` through `09`, three complete outfits, six half-body images, and three full-body images.
- Current version is an untested draft and is neither released nor recommended.

## [3.0.0] — 2026-08-25

### 状态

- Lifecycle: `draft`
- Initial evaluation evidence: `untested`
- Parent version: `2.0.0`

### Evaluation basis

- `RUN-20260825-003` 完成 `MP-ECOM-TOPS-001@1.0.0#en-US` 的6/6追加视觉运行；用户确认六张覆盖不足，需要升级为九张、三套搭配各三张。
- 用户确认全身图腿长不足、整体头部偏大，并要求固定细腰长腿、约1:7.5头身比，以及头顶至胯点与胯点至脚底约4:6。
- 用户确认旧04背面扭头过多；下一版只保留一张标准背面半身图，人物可以不看镜头。
- 用户指定墙面光影动作、互动动作和常规动作参考目录；这些视觉姿态已拆解为提示词内置文字动作库，运行时不依赖本地文件路径。

### Changed

- 输出由六段升级为九段，固定三套完整搭配各三张：A=`01–03`、B=`04–06`、C=`07–09`。
- 每套严格保持完整穿搭、上衣穿法、鞋包配饰和主题空间逐字一致，并包含两张半身与一张全身。
- `01/04/07`成为三套商品主展示，`02`成为全套唯一标准背面，`03/06/09`成为长腿全身。
- 身材锁改为约172cm、纤细健康、细腰、自然窄胯、约1:7.5头身比及约4:6上下身长度；三张全身允许28—35mm、胯部至大腿上段机位和轻微仰拍强化腿长。
- 02要求躯干自然背对镜头，不要求回看镜头，禁止过度扭头、扭颈和扭腰；头发必须移离商品后背结构。
- 场景固定为白色光影工作室、凹凸纹理墙与树叶光影、蓝天海边／沿海公路；墙面组三张全部要求相机光轴垂直墙面、墙体竖线垂直。
- 将用户动作参考拆解成三类可执行文字动作库：常规R 10项、墙面W 5项、互动I 6项；每组三张受控选择三个不同动作，允许重跑变化但禁止无限随机、固定首选和镜像凑数。
- 每组三张至少一张包含撩发／拨发／拢发动作，所有九张具有统一风向、略凌乱发丝、刚停步或转身等生活化抓拍惯性；脸、手和商品主体保持清晰。
- 表情落实为酷感松弛4张、自然笑容3张、俏皮互动2张。
- 下装结构固定为A短裙／裙裤、B结构感短裤／工装短裙、C低腰或中低腰直筒／微喇年轻长裤，并继续禁止成熟通勤与垂感西装阔腿裤组合。

### Compatibility

- Major output-contract change: standalone prompt count changes from 6 to 9, so callers and Run packages must use shots `01` through `09`.
- Input remains two shared references and output remains one standalone vertical `3:4` image prompt per block.
- Current version is an untested draft and is neither released nor recommended.

## [2.0.0] — 2026-08-25

### 状态

- Lifecycle: `draft`
- Initial evaluation evidence: `untested`
- Parent version: `1.0.0`

### Evaluation basis

- `RUN-20260825-002` 已完成 `1.0.0` 的 6/6 视觉出图。
- 用户确认主要失败为动作僵硬、场景老套、搭配偏成熟，尤其淘汰“衬衫完全放下＋垂感西装阔腿裤＋酒红包＋成熟平底鞋＋直立提包站姿”的第05张组合。
- 方向来自用户提供的 62 张女装上衣／连衣裙主图参考及后续逐项确认，主题定为 18—24 岁女性的美式复古混搭。

### Changed

- 从六套独立搭配改为三套完整造型、每套两个配对机位，提升穿搭和配饰复现稳定性，同时保留明显的套间差异。
- 将第01与第04张设为标准商品锚点；其余机位允许局部塞衣、卷袖、解扣叠穿和当外搭等非破坏性穿法。
- 增加 18—24 岁视觉年龄锁、年轻化发型锁与风吹发丝规则；允许脱离图1盘发，但发色、发际线和发质必须一致。
- 场景重构为白色光影工作室、凹凸纹理墙与斑驳树影、复古建筑街头、蓝天郊外海边，并允许室外视角随动作变化。
- 为每个机位建立六项专属动作池；先过滤不兼容项再恰好选择一项，允许重跑变化，但禁止完全随机、固定首选、重复动作和镜像凑数。
- 表情落实为酷感松弛 3 张、自然笑容 2 张、俏皮互动 1 张，并与动作和场景绑定。
- 新增年轻化配色与反成熟通勤硬规则；首选卡其、咖色、黑、米白、白、棕、粉、黄，酒红色仅可极少使用且不得作为成熟感默认方案。
- 保持前四张半身、后两张全身、真实皮肤纹理、无磨皮和两参考图输入契约。

### Compatibility

- Major behavior change: 原六套自由搭配／自由动作结构不再兼容，改为三套配对造型、商品锚点和受控随机动作池。
- 输入仍为两张共享参考图，输出仍为六段独立提示词、单图 `3:4`，因此调用层接口保持兼容。
- 当前仍是未测试草稿，不得作为正式版或推荐版引用。

## [1.0.0] — 2026-08-25

### 状态

- Lifecycle: `draft`
- Initial evaluation evidence: `untested`
- Parent version: none

### Added

- 建立图1人物身份与图2核心上衣商品的双参考输入契约，并明确两张图同时对思考模型和下游生图模型可见。
- 建立同一成年女模特的身份锁与固定身材锁，要求六段提示词逐字复用且不得跨图漂移。
- 建立上衣颜色、材质、纹理、版型、结构、细节和正反面关系的商品锁与最高优先级。
- 建立六套按商品调性自由生成、彼此明显不同的搭配、场景、光影、动作与表情规划。
- 固定第01—04段为腿部完全出框的半身图，第05—06段为头到脚完整全身图。
- 建立真实摄影、无磨皮、克制呈现皮肤纹理与自然瑕疵的人像要求。
- 建立恰好六段完整、自包含生图提示词的唯一正常输出格式。
- 创建中文母版与英文语义等价优化版。

### Compatibility

- Initial draft; no parent version.
- 尚未发布或执行文字／视觉评估，不得作为正式版或推荐版引用。
