// wxWidgets fixture: a button that asks a question in a message dialog, and
// a table with column headers. The same window as the *_dialogs.py fixtures
// of the other toolkits, so that one list of keys serves all of them.
//
// Built by e2e/run.sh where wxWidgets and a compiler are installed:
//   g++ e2e/fixtures/wx_dialogs.cpp $(wx-config --cxxflags --libs core,base,adv) -o e2e/results/wx_dialogs
#include <wx/dataview.h>
#include <wx/wx.h>

class Frame : public wxFrame {
public:
    Frame() : wxFrame(nullptr, wxID_ANY, "Auri wx Dialogs") {
        auto* panel = new wxPanel(this);
        auto* sizer = new wxBoxSizer(wxVERTICAL);

        auto* button = new wxButton(panel, wxID_ANY, "Delete");
        button->Bind(wxEVT_BUTTON, [this](wxCommandEvent&) {
            wxMessageDialog dialog(this, "Delete the file?", "Confirm", wxOK | wxCANCEL | wxICON_QUESTION);
            dialog.SetExtendedMessage("This cannot be undone.");
            dialog.SetOKCancelLabels("Delete", "Cancel");
            dialog.ShowModal();
        });
        sizer->Add(button, 0, wxALL, 6);

        auto* files = new wxDataViewListCtrl(panel, wxID_ANY);
        files->SetName("Files");
        files->AppendTextColumn("Name");
        files->AppendTextColumn("Size");
        files->AppendTextColumn("Changed");
        const char* rows[3][3] = {{"report.odt", "12 KB", "Monday"}, {"notes.txt", "1 KB", "Tuesday"}, {"main.rs", "8 KB", "Friday"}};
        for (const auto& row : rows) {
            wxVector<wxVariant> cells;
            for (const char* cell : row) {
                cells.push_back(wxVariant(cell));
            }
            files->AppendItem(cells);
        }
        sizer->Add(files, 1, wxEXPAND | wxALL, 6);

        panel->SetSizer(sizer);
        SetSize(480, 320);
        button->SetFocus();
    }
};

class App : public wxApp {
public:
    bool OnInit() override {
        (new Frame())->Show();
        return true;
    }
};

wxIMPLEMENT_APP(App);
