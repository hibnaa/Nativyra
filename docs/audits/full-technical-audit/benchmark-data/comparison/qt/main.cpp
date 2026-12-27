#include <QtWidgets>
int main(int c, char **v) {
    QApplication a(c, v); QWidget w; w.setWindowTitle("cmp"); w.resize(800, 600);
    auto *l = new QVBoxLayout(&w); auto *h = new QLabel("Comparison"); auto f = h->font(); f.setPixelSize(22); h->setFont(f); l->addWidget(h);
    auto *r = new QHBoxLayout; r->addWidget(new QPushButton("Run")); r->addWidget(new QLineEdit("text")); l->addLayout(r);
    QStringList s; for (int i = 0; i < 10000; ++i) s << QString("Row %1").arg(i);
    auto *q = new QListView; q->setUniformItemSizes(true); q->setModel(new QStringListModel(s, q)); l->addWidget(q);
    w.show(); return a.exec();
}
