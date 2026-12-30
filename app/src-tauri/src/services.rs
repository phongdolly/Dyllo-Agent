// Danh muc dich vu ben thu ba: tim, huong dan dang ky, ten bien moi truong.
// Dyllo khong tu tao tai khoan thay nguoi dung; app huong dan tung buoc va mo trang dang ky.
use serde_json::{json, Value};

struct Service {
    key: &'static str,
    name: &'static str,
    category: &'static str,
    what: &'static str,
    url: &'static str,
    env: &'static [&'static str],
    steps: &'static [&'static str],
    keys: &'static str,
}

const SERVICES: &[Service] = &[
    Service {
        key: "supabase", name: "Supabase", category: "Cơ sở dữ liệu & đăng nhập",
        what: "Postgres miễn phí kèm đăng nhập, lưu tệp, API tự sinh.",
        url: "https://supabase.com/dashboard/sign-up", env: &["SUPABASE_URL", "SUPABASE_ANON_KEY", "SUPABASE_SERVICE_ROLE_KEY"],
        steps: &["Mở trang đăng ký, tạo tài khoản (miễn phí).", "Bấm New project, chọn tên và mật khẩu cơ sở dữ liệu.", "Vào Project Settings > API để chép URL và các khóa anon/service_role.", "Dán vào tệp .env của dự án (mình có thể tự thêm)."],
        keys: "supabase database postgres auth login đăng nhập",
    },
    Service {
        key: "neon", name: "Neon", category: "Cơ sở dữ liệu",
        what: "Postgres serverless miễn phí, mạnh cho ứng dụng web.",
        url: "https://console.neon.tech/signup", env: &["DATABASE_URL"],
        steps: &["Đăng ký bằng GitHub hoặc email.", "Tạo project mới, chọn vùng gần Việt Nam (Singapore).", "Chép Connection string vào DATABASE_URL."],
        keys: "neon postgres database sql cơ sở dữ liệu",
    },
    Service {
        key: "vercel", name: "Vercel", category: "Đăng web",
        what: "Đưa web tĩnh hoặc Next.js lên mạng miễn phí, có tên miền .vercel.app.",
        url: "https://vercel.com/signup", env: &["VERCEL_TOKEN"],
        steps: &["Đăng ký bằng GitHub.", "Cài CLI: npm i -g vercel (cần Node.js).", "Chạy vercel login rồi vercel --prod trong thư mục dự án.", "Hoặc kéo thả thư mục trên trang Vercel."],
        keys: "vercel hosting deploy đăng web static",
    },
    Service {
        key: "netlify", name: "Netlify", category: "Đăng web",
        what: "Đăng web tĩnh miễn phí, kéo thả cả thư mục.",
        url: "https://app.netlify.com/signup", env: &["NETLIFY_AUTH_TOKEN", "NETLIFY_SITE_ID"],
        steps: &["Đăng ký tài khoản.", "Vào Sites > Add new site > Deploy manually, kéo thả thư mục có index.html.", "Hoặc tạo token tại User settings > Applications để đăng bằng CLI."],
        keys: "netlify hosting deploy đăng web static",
    },
    Service {
        key: "cloudflare", name: "Cloudflare", category: "Đăng web & lưu trữ",
        what: "Cloudflare Pages (web tĩnh), R2 (lưu tệp), Workers (hàm chạy trên mạng).",
        url: "https://dash.cloudflare.com/sign-up", env: &["CLOUDFLARE_API_TOKEN", "CLOUDFLARE_ACCOUNT_ID"],
        steps: &["Tạo tài khoản Cloudflare.", "Vào Workers & Pages để tạo Pages project và tải thư mục web lên.", "Vào My Profile > API Tokens để tạo token nếu cần CLI."],
        keys: "cloudflare pages workers r2 hosting storage đăng web",
    },
    Service {
        key: "railway", name: "Railway", category: "Máy chủ",
        what: "Chạy backend, bot, cơ sở dữ liệu trên mạng, có gói dùng thử.",
        url: "https://railway.com/new", env: &["RAILWAY_TOKEN"],
        steps: &["Đăng ký bằng GitHub.", "New Project > Deploy from GitHub repo hoặc Empty project.", "Thêm biến môi trường trong tab Variables."],
        keys: "railway server backend deploy hosting máy chủ",
    },
    Service {
        key: "render", name: "Render", category: "Máy chủ",
        what: "Chạy web service và cron miễn phí (gói free ngủ khi rảnh).",
        url: "https://dashboard.render.com/register", env: &["RENDER_API_KEY"],
        steps: &["Đăng ký bằng GitHub.", "New > Web Service, nối kho GitHub.", "Chọn gói Free rồi Deploy."],
        keys: "render server backend hosting máy chủ cron",
    },
    Service {
        key: "stripe", name: "Stripe", category: "Thanh toán",
        what: "Nhận thanh toán thẻ quốc tế, có chế độ thử nghiệm miễn phí.",
        url: "https://dashboard.stripe.com/register", env: &["STRIPE_SECRET_KEY", "STRIPE_PUBLISHABLE_KEY", "STRIPE_WEBHOOK_SECRET"],
        steps: &["Đăng ký tài khoản Stripe (cần thông tin doanh nghiệp/cá nhân để rút tiền).", "Bật Test mode để thử miễn phí.", "Vào Developers > API keys để chép khóa thử nghiệm.", "Thêm webhook tại Developers > Webhooks nếu cần."],
        keys: "stripe payment thanh toán thẻ hóa đơn",
    },
    Service {
        key: "resend", name: "Resend", category: "Email",
        what: "Gửi email giao dịch từ ứng dụng (miễn phí vài nghìn email/tháng).",
        url: "https://resend.com/signup", env: &["RESEND_API_KEY"],
        steps: &["Đăng ký tài khoản.", "Thêm tên miền gửi email và cấu hình DNS (hoặc dùng tên miền thử nghiệm onboarding@resend.dev).", "Vào API Keys để tạo khóa."],
        keys: "resend email mail gửi thư smtp",
    },
    Service {
        key: "upstash", name: "Upstash", category: "Cơ sở dữ liệu",
        what: "Redis và Kafka serverless miễn phí cho bộ nhớ đệm, hàng đợi.",
        url: "https://console.upstash.com/login", env: &["UPSTASH_REDIS_REST_URL", "UPSTASH_REDIS_REST_TOKEN"],
        steps: &["Đăng ký bằng GitHub hoặc Google.", "Create Database > Redis, chọn vùng Singapore.", "Chép REST URL và REST TOKEN."],
        keys: "upstash redis cache queue hàng đợi cơ sở dữ liệu",
    },
    Service {
        key: "firebase", name: "Firebase", category: "Cơ sở dữ liệu & đăng nhập",
        what: "Cơ sở dữ liệu thời gian thực, đăng nhập, lưu trữ, thông báo đẩy của Google.",
        url: "https://console.firebase.google.com/", env: &["FIREBASE_API_KEY", "FIREBASE_PROJECT_ID"],
        steps: &["Đăng nhập bằng tài khoản Google.", "Add project (miễn phí, có gói Spark).", "Vào Project settings > General để lấy cấu hình web.", "Bật Authentication và Firestore trong menu Build."],
        keys: "firebase google auth realtime database fcm thông báo",
    },
    Service {
        key: "gcloud", name: "Google Cloud", category: "Đám mây",
        what: "Chạy máy chủ ảo, lưu trữ, API Google (dùng thử miễn phí có hạn).",
        url: "https://console.cloud.google.com/freetrial", env: &["GOOGLE_APPLICATION_CREDENTIALS"],
        steps: &["Đăng nhập tài khoản Google, kích hoạt dùng thử nếu cần.", "Tạo project, bật API cần dùng.", "Tạo tài khoản dịch vụ và tải tệp khóa JSON."],
        keys: "google cloud gcp vm storage đám mây",
    },
];

pub fn find(args: &Value) -> String {
    let q = args.get("query").and_then(|v| v.as_str()).unwrap_or("").trim().to_lowercase();
    let mut hits: Vec<&Service> = Vec::new();
    for s in SERVICES {
        if q.is_empty() {
            hits.push(s);
            continue;
        }
        let hay = format!("{} {} {} {} {}", s.key, s.name, s.category, s.what, s.keys).to_lowercase();
        let ok = q.split_whitespace().all(|w| hay.contains(w));
        if ok {
            hits.push(s);
        }
    }
    if hits.is_empty() {
        return format!(
            "Không có dịch vụ nào khớp \"{q}\". Danh mục hiện có: {}.",
            SERVICES.iter().map(|s| s.name).collect::<Vec<_>>().join(", ")
        );
    }
    let mut out = String::from("Dịch vụ phù hợp (dùng service_guide(name) để xem cách đăng ký và biến môi trường):\n");
    for s in hits.iter().take(12) {
        out.push_str(&format!("- {} [{}]: {} — {}\n", s.name, s.category, s.what, s.url));
    }
    out.push_str("Lưu ý: Dyllo không tự tạo tài khoản dịch vụ thay bạn. Mình hướng dẫn từng bước và mở trang đăng ký giúp bạn.\n");
    out
}

pub fn guide(args: &Value) -> String {
    let name = args.get("name").and_then(|v| v.as_str()).unwrap_or("").trim().to_lowercase();
    if name.is_empty() {
        return format!("LỖI: thiếu name. Chọn một trong: {}.", SERVICES.iter().map(|s| s.name).collect::<Vec<_>>().join(", "));
    }
    let found = SERVICES.iter().find(|s| {
        s.key == name || s.name.to_lowercase() == name || s.name.to_lowercase().contains(&name) || name.contains(s.key)
    });
    let Some(s) = found else {
        return format!("LỖI: không có dịch vụ \"{name}\". Danh mục: {}.", SERVICES.iter().map(|s| s.name).collect::<Vec<_>>().join(", "));
    };
    let mut out = format!("### {} — {}\n{}\nTrang đăng ký: {}\nCác bước:\n", s.name, s.category, s.what, s.url);
    for (i, st) in s.steps.iter().enumerate() {
        out.push_str(&format!("{}. {}\n", i + 1, st));
    }
    out.push_str(&format!("Biến môi trường (tệp .env):\n{}", s.env.iter().map(|e| format!("- {e}")).collect::<Vec<_>>().join("\n")));
    out.push_str("\nSau khi bạn có khóa, hãy đưa khóa cho mình để thêm vào .env (nhớ đừng đăng .env lên GitHub). Mình có thể gọi browser_open để mở trang đăng ký cho bạn.");
    out
}

pub fn keys_csv() -> String {
    SERVICES.iter().map(|s| s.key).collect::<Vec<_>>().join(", ")
}

pub fn _unused() -> Value {
    json!({})
}
